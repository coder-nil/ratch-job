use crate::common::app_config::AppConfig;
use crate::common::get_app_version;
use crate::console::v1::console_api_v1;
use crate::openapi::openapi_config;
use crate::openapi::xxljob::xxl_api_config;
use crate::task_drawer;
use actix_web::web::ServiceConfig;
use actix_web::{web, HttpResponse, Responder};
use mime_guess::from_path;
use ratchjob_web_dist_wrap::get_embedded_file;
use std::sync::Arc;

pub(crate) mod console_paths;
mod opendoc;

fn handle_embedded_file_with_cache(path: &str) -> HttpResponse {
    match get_embedded_file(path) {
        Some(content) => {
            let mut resp = HttpResponse::Ok();
            resp.content_type(from_path(path).first_or_octet_stream().as_ref());
            resp.insert_header(("Cache-Control", "max-age=604800, public"));
            resp.body(content.data.into_owned())
        }
        None => HttpResponse::NotFound().body("404 Not Found"),
    }
}

pub(crate) async fn index() -> impl Responder {
    let Some(page) = get_embedded_file("index.html") else {
        return HttpResponse::NotFound().body("404 Not Found");
    };
    // 主题须在发行包样式之后加载。
    let mut html = String::from_utf8_lossy(&page.data).replacen(
        "</head>",
        concat!("<style>", include_str!("console.css"), "</style></head>"),
        1,
    );
    if task_drawer::entry().is_some() {
        html = html.replacen(task_drawer::UPSTREAM_ENTRY, task_drawer::PATCHED_ENTRY, 1);
    }
    HttpResponse::Ok()
        .content_type("text/html; charset=utf-8")
        .insert_header(("Cache-Control", "no-cache"))
        .body(html)
}

#[actix_web::get("/server.svg")]
pub(crate) async fn icon() -> impl Responder {
    handle_embedded_file_with_cache("server.svg")
}

#[actix_web::get("/ratchjob/server.svg")]
pub(crate) async fn console_icon() -> impl Responder {
    handle_embedded_file_with_cache("ratchjob/server.svg")
}

#[actix_web::get("/assets/{_:.*}")]
pub(crate) async fn assets(path: web::Path<String>) -> impl Responder {
    let file = format!("assets/{}", path.as_ref());
    handle_embedded_file_with_cache(&file)
}

#[actix_web::get("/ratchjob/assets/{_:.*}")]
pub(crate) async fn console_assets(path: web::Path<String>) -> impl Responder {
    let file = format!("{}{}", task_drawer::ASSET_DIR, path.as_ref());
    if let Some(name) = file.strip_prefix(task_drawer::PATCHED_ASSET_DIR) {
        let Some(script) = task_drawer::entry() else {
            return HttpResponse::NotFound().body("404 Not Found");
        };
        if file == task_drawer::PATCHED_ENTRY {
            return HttpResponse::Ok()
                .content_type("text/javascript; charset=utf-8")
                .insert_header(("Cache-Control", "no-cache"))
                .body(script);
        }
        return handle_embedded_file_with_cache(&format!("{}{name}", task_drawer::ASSET_DIR));
    }
    handle_embedded_file_with_cache(&file)
}

#[allow(dead_code)]
async fn disable_no_auth_console_index() -> impl Responder {
    let body = "<!DOCTYPE html>
<html lang='en'>
  <head>
    <meta charset='UTF-8' />
    <meta name='viewport' content='width=device-width, initial-scale=1.0' />
    <title>RATCH-JOB</title>
  </head>
  <body>
    <p>请使用控制台: http://localhost:8845/ratchjob/ </p>
  </body>
</html>";
    HttpResponse::Ok().content_type("text/html").body(body)
}

pub async fn about_info() -> impl Responder {
    format!("ratch-job version:{}", get_app_version())
}

pub fn app_config(app_config: Arc<AppConfig>) -> impl FnOnce(&mut ServiceConfig) {
    move |config: &mut ServiceConfig| {
        openapi_config(config);
        xxl_api_config(config, &app_config);
    }
}

pub fn console_config(config: &mut ServiceConfig) {
    console_page_config(config);
    console_api_v1(config);
}
pub fn console_page_config(config: &mut ServiceConfig) {
    config
        .service(icon)
        .service(assets)
        .service(console_icon)
        .service(console_assets)
        .route(console_paths::DOC_CONTENT, web::get().to(opendoc::page));
    for &(old, new) in console_paths::PAGES {
        config.route(new, web::get().to(index));
        if old != new {
            config.route(old, web::get().to(redirect_legacy_page));
        }
        config.route(
            &format!("/ratchjob{old}"),
            web::get().to(redirect_legacy_page),
        );
    }
    for path in [
        "/index",
        "/index.html",
        "/manage",
        "/manage/",
        "/opendoc",
        "/ratchjob",
        "/ratchjob/",
        "/ratchjob/index",
        "/ratchjob/index.html",
        "/ratchjob/manage",
        "/ratchjob/manage/",
        "/ratchjob/opendoc",
    ] {
        config.route(path, web::get().to(redirect_legacy_page));
    }
}

async fn redirect_legacy_page(request: actix_web::HttpRequest) -> HttpResponse {
    let Some(target) = console_paths::legacy_target(request.path()) else {
        return HttpResponse::NotFound().finish();
    };
    let query = request.query_string();
    let location = if query.is_empty() {
        target.to_owned()
    } else {
        format!("{target}?{query}")
    };
    HttpResponse::PermanentRedirect()
        .insert_header((actix_web::http::header::LOCATION, location))
        .finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use actix_web::{test, App};

    #[actix_web::test]
    async fn serves_opendoc_on_the_console_with_the_configured_api_paths() {
        let config = AppConfig {
            http_api_port: 9725,
            xxl_job_prefix_path: "/job-admin".to_owned(),
            ..Default::default()
        };
        let app = test::init_service(
            App::new()
                .app_data(web::Data::new(config))
                .configure(console_page_config),
        )
        .await;
        let request = test::TestRequest::get().uri("/docs/content").to_request();
        let response = test::call_service(&app, request).await;
        assert_eq!(response.status(), 200);
        assert_eq!(
            response.headers().get("Content-Type").unwrap(),
            "text/html; charset=utf-8"
        );
        let body = test::read_body(response).await;
        let html = std::str::from_utf8(&body).unwrap();
        for path in ["/api/registry", "/api/registryRemove", "/api/callback"] {
            assert!(html.contains(&format!("POST /job-admin{path}")));
        }
        assert!(!html.contains("/xxl-job-admin/api/"));
        assert!(html.contains("http://127.0.0.1:9725/ratch/v1/job/create"));
        assert!(html.contains("<table>"));
        assert!(html.contains("<pre><code"));
        assert!(html.contains(r##"href="#section-2""##));
        assert!(html.contains(r#"<h2 id="section-2">"#));

        let request = test::TestRequest::get().uri("/docs").to_request();
        let response = test::call_service(&app, request).await;
        assert_eq!(response.status(), 200);
        let body = test::read_body(response).await;
        assert!(std::str::from_utf8(&body)
            .unwrap()
            .contains(task_drawer::PATCHED_ENTRY));

        use crate::user::permission::UserRoleHelper;
        for path in ["/docs", "/docs/content"] {
            assert!(UserRoleHelper::match_url_by_base(path, "GET"));
            assert!(!UserRoleHelper::match_url_by_base(path, "POST"));
        }
    }

    #[actix_web::test]
    async fn serves_canonical_pages_and_redirects_legacy_links() {
        let app = test::init_service(App::new().configure(console_page_config)).await;
        for &(_, new) in console_paths::PAGES {
            let response =
                test::call_service(&app, test::TestRequest::get().uri(new).to_request()).await;
            assert_eq!(response.status(), 200, "{new}");
        }
        for (old, new) in [
            ("/ratchjob/", "/"),
            ("/manage/index", "/"),
            (
                "/ratchjob/manage/job/task?jobId=42&filter=a%2Bb",
                "/jobs/runs?jobId=42&filter=a%2Bb",
            ),
            ("/ratchjob/p/login", "/login"),
            ("/ratchjob/opendoc", "/docs/content"),
        ] {
            let response =
                test::call_service(&app, test::TestRequest::get().uri(old).to_request()).await;
            assert_eq!(response.status(), 308, "{old}");
            assert_eq!(response.headers().get("Location").unwrap(), new);
        }
    }

    #[actix_web::test]
    async fn serves_patched_console_with_isolated_lazy_assets() {
        let app = test::init_service(App::new().configure(console_page_config)).await;
        let req = test::TestRequest::get().uri("/namespaces").to_request();
        let response = test::call_service(&app, req).await;
        assert_eq!(response.status(), 200);
        assert_eq!(response.headers().get("Cache-Control").unwrap(), "no-cache");
        let body = test::read_body(response).await;
        let html = std::str::from_utf8(&body).unwrap();
        assert!(html.contains(&format!(r#"src="/{}""#, task_drawer::PATCHED_ENTRY)));
        assert!(!html.contains(&format!(r#"src="/{}""#, task_drawer::UPSTREAM_ENTRY)));

        let req = test::TestRequest::get()
            .uri(&format!("/{}", task_drawer::PATCHED_ENTRY))
            .to_request();
        let response = test::call_service(&app, req).await;
        assert_eq!(response.status(), 200);
        assert_eq!(response.headers().get("Cache-Control").unwrap(), "no-cache");
        let body = test::read_body(response).await;
        assert_eq!(body.as_ref(), task_drawer::entry().unwrap().as_bytes());

        let entry_name = task_drawer::UPSTREAM_ENTRY
            .strip_prefix(task_drawer::ASSET_DIR)
            .unwrap();
        assert_eq!(
            task_drawer::PATCHED_ENTRY.strip_prefix(task_drawer::PATCHED_ASSET_DIR),
            Some(entry_name)
        );
        for name in [
            "NamespaceListPage-1b0d147a.js",
            "NamespaceListPage-111f3af3.css",
            "AppMonitor-1a7b8d23.js",
            "AppMonitor-16587244.css",
        ] {
            let original = get_embedded_file(&format!("{}{name}", task_drawer::ASSET_DIR)).unwrap();
            let req = test::TestRequest::get()
                .uri(&format!("/{}{name}", task_drawer::PATCHED_ASSET_DIR))
                .to_request();
            let response = test::call_service(&app, req).await;
            assert_eq!(response.status(), 200, "{name}");
            let body = test::read_body(response).await;
            assert_eq!(body.as_ref(), original.data.as_ref(), "{name}");
            if name.ends_with(".js") {
                let script = std::str::from_utf8(&body).unwrap();
                assert!(script.contains(&format!(r#"from"./{entry_name}""#)));
            }
        }
    }
}
