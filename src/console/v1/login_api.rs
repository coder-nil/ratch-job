use std::{net::IpAddr, sync::Arc};

use actix_web::{
    cookie::Cookie,
    http::header,
    web::{self, Data},
    HttpRequest, HttpResponse, Responder,
};
use captcha::filters::{Grid, Noise};
use captcha::Captcha;
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::cache::actor_model::{CacheManagerRaftReq, CacheManagerRaftResult, SetInfo};
use crate::cache::model::{CacheKey, CacheType, CacheValue};
use crate::common::constant::CONSOLE_TOKEN_COOKIE_KEY;
use crate::common::crypto_utils;
use crate::common::datetime_utils::now_second_i32;
use crate::common::model::{ApiResult, UserSession};
use crate::common::share_data::ShareData;
use crate::console::model::login_model::{LoginParam, LoginToken};
use crate::raft::store::{ClientRequest, ClientResponse};
use crate::user::actor_model::{UserManagerRaftResult, UserManagerReq};

const CAPTCHA_COOKIE: &str = "ratch_captcha_token";
const CAPTCHA_REQUIRED: &str = "Captcha-Required";
const CAPTCHA_TTL: i32 = 300;

fn failure_key(username: &str, peer: Option<IpAddr>) -> CacheKey {
    // 只信任连接来源，不使用可由客户端伪造的转发请求头。
    let source = peer
        .map(|ip| ip.to_canonical().to_string())
        .unwrap_or_default();
    let digest = Sha256::digest(format!("{source}\n{username}"));
    CacheKey::new(
        CacheType::String,
        Arc::new(format!("LoginCaptchaRequired_{digest:x}")),
    )
}

fn captcha_key(token: &str) -> CacheKey {
    CacheKey::new(CacheType::String, Arc::new(format!("Captcha_{token}")))
}

fn cache_entry(key: CacheKey, value: CacheValue, ttl: i32) -> SetInfo {
    SetInfo {
        key,
        value,
        ttl,
        now: now_second_i32(),
        nx: false,
        xx: false,
    }
}

async fn cache_request(
    app: &ShareData,
    req: CacheManagerRaftReq,
) -> anyhow::Result<CacheManagerRaftResult> {
    match app
        .raft_request_route
        .request(ClientRequest::CacheReq { req })
        .await?
    {
        ClientResponse::CacheResp { resp } => Ok(resp),
        _ => anyhow::bail!("unexpected login cache response"),
    }
}

fn login_error(code: &str, required: bool) -> HttpResponse {
    let mut response = HttpResponse::Ok();
    if required {
        response.insert_header((CAPTCHA_REQUIRED, "true"));
    }
    response.json(ApiResult::<()>::error(code.to_owned(), None))
}

fn valid_captcha_token(token: &str) -> bool {
    token.len() == 32 && token.bytes().all(|byte| byte.is_ascii_hexdigit())
}

async fn check_captcha(app: &ShareData, token: &str, code: Option<&str>) -> anyhow::Result<bool> {
    let Some(code) = code.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(false);
    };
    if !valid_captcha_token(token) {
        return Ok(false);
    }
    // 在 Raft 中原子读取并作废同一张验证码，不能重复提交它来尝试密码。
    let taken = cache_request(
        app,
        CacheManagerRaftReq::GetSet(cache_entry(
            captcha_key(token),
            CacheValue::String(Arc::new(String::new())),
            0,
        )),
    )
    .await?;
    Ok(
        matches!(taken, CacheManagerRaftResult::Value(CacheValue::String(expected))
        if !expected.is_empty() && expected.eq_ignore_ascii_case(code)),
    )
}

pub async fn login(
    request: HttpRequest,
    app: Data<Arc<ShareData>>,
    web::Form(param): web::Form<LoginParam>,
) -> actix_web::Result<impl Responder> {
    let captcha_token = request
        .cookie(CAPTCHA_COOKIE)
        .map(|cookie| cookie.value().to_owned())
        .unwrap_or_default();
    let failure_key = app
        .app_config
        .console_captcha_enable
        .then(|| failure_key(&param.username, request.peer_addr().map(|addr| addr.ip())));
    let mut captcha_required = false;
    if let Some(key) = &failure_key {
        captcha_required = match cache_request(&app, CacheManagerRaftReq::Exists(key.clone())).await
        {
            Ok(CacheManagerRaftResult::Exists(required)) => required,
            _ => return Ok(login_error("SYSTEM_ERROR", false)),
        };
        if captcha_required {
            match check_captcha(&app, &captcha_token, param.captcha.as_deref()).await {
                Ok(true) => (),
                Ok(false) => return Ok(login_error("CAPTCHA_CHECK_ERROR", true)),
                Err(_) => return Ok(login_error("SYSTEM_ERROR", false)),
            }
        }
    }

    // TODO：图形验证码不替代登录限流。
    let password = match decode_password(&param.password, &captcha_token) {
        Ok(password) => password,
        Err(_) if captcha_required => return Ok(login_error("CAPTCHA_CHECK_ERROR", true)),
        Err(_) => return Ok(login_error("SYSTEM_ERROR", false)),
    };
    let msg = UserManagerReq::CheckUser {
        name: param.username,
        password,
    };
    let user = match app.user_manager.send(msg).await {
        Ok(Ok(UserManagerRaftResult::CheckUser(true, user))) => user,
        // 不存在的账号与密码错误一视同仁。
        Ok(Ok(UserManagerRaftResult::CheckUser(false, _) | UserManagerRaftResult::None)) => {
            if let Some(key) = failure_key {
                let entry = cache_entry(
                    key,
                    CacheValue::String(Arc::new("1".to_owned())),
                    CAPTCHA_TTL,
                );
                if !matches!(
                    cache_request(&app, CacheManagerRaftReq::Set(entry)).await,
                    Ok(CacheManagerRaftResult::Ok)
                ) {
                    return Ok(login_error("SYSTEM_ERROR", false));
                }
            }
            return Ok(login_error(
                "USER_CHECK_ERROR",
                app.app_config.console_captcha_enable,
            ));
        }
        _ => return Ok(login_error("SYSTEM_ERROR", false)),
    };

    let token = Arc::new(format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    ));
    let session = Arc::new(UserSession {
        username: user.username,
        nickname: user.nickname,
        roles: user.roles,
        extend_infos: user.extend_info,
        namespace_privilege: user.namespace_privilege,
        app_privilege: user.app_privilege,
        refresh_time: now_second_i32() as u32,
    });
    let entry = cache_entry(
        CacheKey::new(CacheType::UserSession, token.clone()),
        CacheValue::UserSession(session),
        app.app_config.console_login_timeout,
    );
    if !matches!(
        cache_request(&app, CacheManagerRaftReq::Set(entry)).await,
        Ok(CacheManagerRaftResult::Ok)
    ) {
        return Ok(login_error("SYSTEM_ERROR", false));
    }
    if let Some(key) = failure_key.filter(|_| captcha_required) {
        if let Err(error) = cache_request(&app, CacheManagerRaftReq::Remove(key)).await {
            log::warn!("could not clear login CAPTCHA requirement: {error}");
        }
    }

    Ok(HttpResponse::Ok()
        .cookie(
            Cookie::build(CONSOLE_TOKEN_COOKIE_KEY, token.as_str())
                .path("/")
                .http_only(true)
                .finish(),
        )
        .cookie(
            Cookie::build(CAPTCHA_COOKIE, "")
                .path("/")
                .http_only(true)
                .finish(),
        )
        .json(ApiResult::success(Some(LoginToken {
            token: token.to_string(),
        }))))
}

fn decode_password(password: &str, captcha_token: &str) -> anyhow::Result<String> {
    let password_data = crypto_utils::decode_base64(password)?;
    if captcha_token.is_empty() {
        return Ok(String::from_utf8(password_data)?);
    }
    anyhow::ensure!(valid_captcha_token(captcha_token), "invalid CAPTCHA token");
    let (key, iv) = captcha_token.split_at(16);
    Ok(String::from_utf8(crypto_utils::decrypt_aes128(
        key,
        iv,
        &password_data,
    )?)?)
}

#[derive(Deserialize)]
pub struct CaptchaQuery {
    challenge: Option<bool>,
}

pub async fn gen_captcha(
    request: HttpRequest,
    app: Data<Arc<ShareData>>,
    query: web::Query<CaptchaQuery>,
) -> actix_web::Result<impl Responder> {
    // 缺省行为兼容旧控制台和客户端；仅请求密码令牌时不生成图片。
    let with_image = app.app_config.console_captcha_enable && query.challenge.unwrap_or(true);
    let existing = request
        .cookie(CAPTCHA_COOKIE)
        .filter(|cookie| valid_captcha_token(cookie.value()));
    let token = match (with_image, existing) {
        (false, Some(cookie)) => cookie.value().to_owned(),
        _ => uuid::Uuid::new_v4().simple().to_string(),
    };
    let mut image = None;
    if with_image {
        let mut captcha = Captcha::new();
        captcha
            .add_chars(4)
            .apply_filter(Noise::new(0.1))
            .apply_filter(Grid::new(8, 8))
            .view(220, 120);
        image = captcha.as_base64();
        if image.is_none() {
            return Ok(login_error("SYSTEM_ERROR", false));
        }
        let code = captcha
            .chars()
            .iter()
            .collect::<String>()
            .to_ascii_uppercase();
        let entry = cache_entry(
            captcha_key(&token),
            CacheValue::String(Arc::new(code)),
            CAPTCHA_TTL,
        );
        if !matches!(
            cache_request(&app, CacheManagerRaftReq::Set(entry)).await,
            Ok(CacheManagerRaftResult::Ok)
        ) {
            return Ok(login_error("SYSTEM_ERROR", false));
        }
    }
    Ok(HttpResponse::Ok()
        .cookie(
            Cookie::build(CAPTCHA_COOKIE, &token)
                .path("/")
                .http_only(true)
                .finish(),
        )
        .insert_header((header::CACHE_CONTROL, "no-store"))
        .insert_header(("Captcha-Token", token))
        .json(ApiResult::success(image)))
}

pub async fn logout(
    request: HttpRequest,
    app: Data<Arc<ShareData>>,
) -> actix_web::Result<impl Responder> {
    let token = if let Some(ck) = request.cookie(CONSOLE_TOKEN_COOKIE_KEY) {
        ck.value().to_owned()
    } else if let Some(v) = request.headers().get("Token") {
        v.to_str().unwrap_or_default().to_owned()
    } else {
        "".to_owned()
    };
    let token = Arc::new(token);
    let cache_req = CacheManagerRaftReq::Remove(CacheKey::new(CacheType::UserSession, token));
    app.raft_request_route
        .request(ClientRequest::CacheReq { req: cache_req })
        .await
        .ok();
    Ok(HttpResponse::Ok()
        .cookie(
            Cookie::build(CONSOLE_TOKEN_COOKIE_KEY, "")
                .path("/")
                .http_only(true)
                .finish(),
        )
        .json(ApiResult::success(Some(true))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::{app_config::AppConfig, tempfile::TempFile};
    use crate::starter::{build_share_data, config_factory};
    use actix_web::{test, App};
    use std::{net::SocketAddr, time::Duration};

    #[actix_web::test]
    async fn requires_captcha_after_failed_login_and_clears_it_after_success() {
        let dir = std::env::temp_dir().join(format!("ratchjob-login-{}", uuid::Uuid::new_v4()));
        let _cleanup = TempFile::new(dir.clone());
        let username = Arc::new("login-test".to_owned());
        let password = "login-test-password";
        let config = AppConfig {
            local_db_dir: dir.to_string_lossy().into_owned(),
            raft_node_id: 1,
            raft_node_addr: "127.0.0.1:0".to_owned(),
            raft_auto_init: true,
            init_admin_username: username.to_string(),
            init_admin_password: password.to_owned(),
            console_captcha_enable: true,
            console_login_timeout: 3600,
            ..AppConfig::init_from_env()
        };
        let app = build_share_data(config_factory(Arc::new(config)).await.unwrap()).unwrap();
        tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                if matches!(
                    app.user_manager
                        .send(UserManagerReq::Query {
                            name: username.clone()
                        })
                        .await,
                    Ok(Ok(UserManagerRaftResult::QueryUser(Some(_))))
                ) {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        })
        .await
        .expect("test user initialized");

        let service = test::init_service(
            App::new()
                .app_data(Data::new(app.clone()))
                .route("/login", web::post().to(login)),
        )
        .await;
        let peer: SocketAddr = "127.0.0.1:12345".parse().unwrap();
        let attempt = |name: &str, password: &str, challenge: Option<(&str, &str)>| {
            let request = test::TestRequest::post().uri("/login").peer_addr(peer);
            let (request, encoded, captcha) = match challenge {
                Some((token, code)) => {
                    let (key, iv) = token.split_at(16);
                    let bytes = crypto_utils::encrypt_aes128(key, iv, password.as_bytes()).unwrap();
                    (
                        request.cookie(Cookie::new(CAPTCHA_COOKIE, token.to_owned())),
                        crypto_utils::encode_base64(&bytes),
                        Some(code.to_owned()),
                    )
                }
                None => (
                    request,
                    crypto_utils::encode_base64(password.as_bytes()),
                    None,
                ),
            };
            request
                .set_form(LoginParam {
                    username: Arc::new(name.to_owned()),
                    password: encoded,
                    captcha,
                })
                .to_request()
        };
        let assert_error = |body: serde_json::Value, code: &str| assert_eq!(body["code"], code);

        for name in [username.as_str(), "missing-test-user"] {
            let response = test::call_service(&service, attempt(name, "wrong", None)).await;
            assert_eq!(response.headers().get(CAPTCHA_REQUIRED).unwrap(), "true");
            assert_error(test::read_body_json(response).await, "USER_CHECK_ERROR");
            assert_error(
                test::call_and_read_body_json(&service, attempt(name, password, None)).await,
                "CAPTCHA_CHECK_ERROR",
            );
        }

        for (index, credential) in ["wrong", password].into_iter().enumerate() {
            let token = format!("{index:032x}");
            let entry = cache_entry(
                captcha_key(&token),
                CacheValue::String(Arc::new("TEST".to_owned())),
                CAPTCHA_TTL,
            );
            cache_request(&app, CacheManagerRaftReq::Set(entry))
                .await
                .unwrap();
            let body: serde_json::Value = test::call_and_read_body_json(
                &service,
                attempt(&username, credential, Some((&token, "test"))),
            )
            .await;
            if index == 0 {
                assert_error(body, "USER_CHECK_ERROR");
                assert_error(
                    test::call_and_read_body_json(
                        &service,
                        attempt(&username, password, Some((&token, "test"))),
                    )
                    .await,
                    "CAPTCHA_CHECK_ERROR",
                );
            } else {
                assert_eq!(body["success"], true);
            }
        }
        let body: serde_json::Value =
            test::call_and_read_body_json(&service, attempt(&username, password, None)).await;
        assert_eq!(body["success"], true);
        app.raft.shutdown().await.unwrap();
    }
}
