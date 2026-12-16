use crate::app::access::{ExecutorAuth, ACCESS_TOKEN_HEADER};
use crate::app::model::{AppInstanceParam, AppKey, AppManagerRaftReq, AppManagerRaftResult};
use crate::common::datetime_utils::{now_millis_i64, now_second_u32};
use crate::common::registry_util;
use crate::common::share_data::ShareData;
use crate::openapi::xxljob::model::server_request::{CallbackParam, RegistryParam};
use crate::openapi::xxljob::model::{xxl_api_empty_success, XxlApiResult};
use crate::raft::cluster::handle_route;
use crate::raft::cluster::model::{RouteAddr, RouterRequest, RouterResponse};
use crate::raft::store::{ClientRequest, ClientResponse};
use crate::schedule::batch_call::BatchCallManagerReq;
use actix_web::web::Data;
use actix_web::{web, HttpRequest, HttpResponse, Responder};
use std::collections::HashSet;
use std::sync::Arc;

fn request_auth(req: &HttpRequest, share_data: &ShareData) -> ExecutorAuth {
    ExecutorAuth::new(
        req.headers()
            .get(ACCESS_TOKEN_HEADER)
            .map(|value| value.as_bytes()),
        &share_data.app_config.xxl_default_access_token,
    )
}

fn access_denied() -> HttpResponse {
    HttpResponse::Ok().json(XxlApiResult::<()>::fail(Some(
        "access-token is error".to_string(),
    )))
}

pub(crate) async fn register(
    req: HttpRequest,
    share_data: Data<Arc<ShareData>>,
    web::Json(param): web::Json<RegistryParam>,
) -> impl Responder {
    change_registration(&req, &share_data, param, true).await
}

pub(crate) async fn unregister(
    req: HttpRequest,
    share_data: Data<Arc<ShareData>>,
    web::Json(param): web::Json<RegistryParam>,
) -> impl Responder {
    change_registration(&req, &share_data, param, false).await
}

async fn change_registration(
    req: &HttpRequest,
    share_data: &ShareData,
    param: RegistryParam,
    register: bool,
) -> HttpResponse {
    let parsed = registry_util::parse_registry_key(&param.registry_key);
    let app_param = AppInstanceParam {
        app_key: AppKey::new(parsed.app_name.clone(), parsed.namespace),
        instance_addr: param.registry_value.clone(),
        last_modified_time: now_second_u32(),
        auth: Some(request_auth(req, share_data)),
    };
    let req = if register {
        AppManagerRaftReq::RegisterInstance(app_param)
    } else {
        AppManagerRaftReq::UnregisterInstance(app_param)
    };
    match share_data
        .raft_request_route
        .request(ClientRequest::AppReq { req })
        .await
    {
        Ok(ClientResponse::AppResp {
            resp: AppManagerRaftResult::None,
        }) => HttpResponse::Ok().json(xxl_api_empty_success()),
        Ok(ClientResponse::AppResp {
            resp: AppManagerRaftResult::Unauthorized,
        }) => access_denied(),
        _ => {
            let action = if register { "register" } else { "unregister" };
            let error_msg = format!(
                "{} error,app_name:{},addr:{}",
                action, parsed.app_name, param.registry_value
            );
            log::error!("{}", &error_msg);
            HttpResponse::Ok().json(XxlApiResult::<()>::fail(Some(error_msg)))
        }
    }
}

async fn check_callback_access(
    share_data: &Arc<ShareData>,
    auth: ExecutorAuth,
    ids: Vec<u64>,
) -> anyhow::Result<Option<Vec<u64>>> {
    let route = &share_data.raft_request_route;
    let request = RouterRequest::CheckExecutorCallback(ids, auth);
    let response = match route.get_route_addr().await? {
        RouteAddr::Local => handle_route(share_data, request).await?,
        RouteAddr::Remote(node_id, _) => route.request_to_target(request, node_id).await?,
        RouteAddr::Unknown => anyhow::bail!("Raft leader unavailable"),
    };
    match response {
        RouterResponse::ExecutorCallbackAccess(ids) => Ok(ids),
        _ => anyhow::bail!("invalid callback authorization response"),
    }
}

pub(crate) async fn callback(
    req: HttpRequest,
    share_data: Data<Arc<ShareData>>,
    web::Json(mut params): web::Json<Vec<CallbackParam>>,
) -> impl Responder {
    let now = now_millis_i64();
    let ids = params.iter().map(|p| p.log_id).collect();
    let valid_ids: HashSet<_> =
        match check_callback_access(&share_data, request_auth(&req, &share_data), ids).await {
            Ok(Some(ids)) => ids.into_iter().collect(),
            Ok(None) => return access_denied(),
            Err(err) => {
                log::warn!("callback authorization unavailable: {}", err);
                return HttpResponse::Ok()
                    .json(XxlApiResult::<()>::fail(Some("callback error".to_string())));
            }
        };
    params.retain(|p| valid_ids.contains(&p.log_id));
    if params.is_empty() {
        return HttpResponse::Ok().json(xxl_api_empty_success());
    }
    for param in &mut params {
        // The executor reports the task start time; store the callback receipt time instead.
        param.log_date_time = now;
    }
    match share_data
        .batch_call_manager
        .send(BatchCallManagerReq::Callback(params))
        .await
    {
        Ok(Ok(())) => HttpResponse::Ok().json(xxl_api_empty_success()),
        _ => HttpResponse::Ok().json(XxlApiResult::<()>::fail(Some("callback error".to_string()))),
    }
}
