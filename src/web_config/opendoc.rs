use crate::common::app_config::AppConfig;
use actix_web::{web, HttpResponse, Responder};
use pulldown_cmark::{html, Options, Parser};

fn render_document(markdown: &str, config: &AppConfig) -> String {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_FOOTNOTES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TASKLISTS);

    let mut body = String::new();
    html::push_html(&mut body, Parser::new_ext(markdown, options));
    let body = body
        .replace("/xxl-job-admin", &config.xxl_job_prefix_path)
        .replace(
            "http://127.0.0.1:8725",
            &format!("http://127.0.0.1:{}", config.http_api_port),
        );
    let mut section = 0;
    let mut toc = String::new();
    let mut rendered_body = String::new();
    for line in body.lines() {
        if let Some(title) = line
            .strip_prefix("<h2>")
            .and_then(|line| line.strip_suffix("</h2>"))
        {
            section += 1;
            toc.push_str(&format!("<a href=\"#section-{section}\">{title}</a>"));
            rendered_body.push_str(&format!("<h2 id=\"section-{section}\">{title}</h2>\n"));
        } else {
            rendered_body.push_str(line);
            rendered_body.push('\n');
        }
    }
    let body = rendered_body;
    format!(
        r#"<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><meta name="color-scheme" content="light dark"><title>OpenDoc · Ratch Job</title><style>
:root{{color-scheme:light dark;--bg:#f5f7fa;--paper:#fff;--ink:#1c2b3a;--muted:#607184;--line:#dce4ec;--accent:#215dd7;--code:#eff3f7;--soft:#eaf2ff}}@media(prefers-color-scheme:dark){{:root{{--bg:#111821;--paper:#18222e;--ink:#e4edf5;--muted:#a4b6c7;--line:#344250;--accent:#87b0ff;--code:#101923;--soft:#1e324d}}}}*{{box-sizing:border-box}}html{{scroll-behavior:smooth;scroll-padding-top:24px}}body{{margin:0;background:var(--bg);color:var(--ink);font:15px/1.7 system-ui,-apple-system,"PingFang SC","Microsoft YaHei",sans-serif}}a{{color:var(--accent);text-decoration:none}}a:hover{{text-decoration:underline}}a:focus-visible{{outline:2px solid var(--accent);outline-offset:3px}}.layout{{display:grid;grid-template-columns:250px minmax(0,850px);justify-content:center;gap:36px;max-width:1260px;margin:auto;padding:36px 32px 90px}}aside{{position:sticky;top:28px;align-self:start;max-height:calc(100vh - 56px);overflow:auto}}.brand{{font-size:20px;font-weight:700;letter-spacing:-.035em}}.caption{{color:var(--muted);font-size:13px;margin:2px 0 20px}}nav{{display:grid;gap:2px}}nav a{{padding:5px 9px;border-radius:5px;color:var(--muted);font-size:13px}}nav a:hover{{background:var(--soft);text-decoration:none}}.content{{min-width:0;background:var(--paper);border:1px solid var(--line);border-radius:8px;padding:clamp(22px,4.5vw,52px)}}.content h1{{font-size:clamp(27px,4vw,36px);letter-spacing:-.04em;line-height:1.2;margin:0 0 16px}}.content h2{{font-size:24px;letter-spacing:-.025em;line-height:1.35;margin:52px 0 16px;padding-bottom:11px;border-bottom:1px solid var(--line);scroll-margin-top:20px}}.content h3{{font-size:18px;margin:28px 0 10px}}p,ul,ol{{margin:12px 0}}.content li+li{{margin-top:5px}}blockquote{{margin:18px 0;padding:12px 17px;border-left:3px solid var(--accent);background:var(--soft)}}code,pre{{font-family:ui-monospace,SFMono-Regular,Menlo,Monaco,Consolas,monospace;font-size:.88em}}:not(pre)>code{{background:var(--code);border-radius:4px;padding:2px 5px}}pre{{overflow:auto;padding:17px 19px;border:1px solid var(--line);border-radius:6px;background:var(--code);line-height:1.65}}pre code{{white-space:pre}}table{{display:block;overflow:auto;border-collapse:collapse;margin:20px 0;width:100%;font-size:14px}}th,td{{padding:9px 13px;text-align:left;vertical-align:top;border:1px solid var(--line);min-width:90px}}th{{background:var(--soft);font-weight:650}}hr{{border:0;border-top:1px solid var(--line);margin:40px 0}}.note{{color:var(--muted);font-size:13px;margin:0 0 24px}}@media(max-width:850px){{.layout{{grid-template-columns:minmax(0,1fr);gap:14px;padding:18px 14px 42px}}aside{{position:static;max-height:none}}nav{{display:flex;overflow:auto;padding-bottom:6px}}nav a{{white-space:nowrap;padding:5px 9px}}.content{{padding:22px 17px}}.content h2{{margin-top:38px}}}}
</style></head><body><div class="layout"><aside><div class="brand">Ratch Job</div><div class="caption">OpenDoc · HTTP 接口</div><nav>{toc}</nav></aside><main class="content"><p class="note">页面根据本节点配置显示 HTTP API 端口和执行器接口前缀。HTTP API 示例：<code>http://127.0.0.1:{port}</code></p>{body}</main></div></body></html>"#,
        port = config.http_api_port,
        toc = toc,
        body = body
    )
}

pub(crate) async fn page(config: web::Data<AppConfig>) -> impl Responder {
    let markdown = include_str!("../../doc/open-api.md");
    HttpResponse::Ok()
        .content_type("text/html; charset=utf-8")
        .insert_header(("Cache-Control", "no-cache"))
        .body(render_document(markdown, &config))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_executor_prefix_and_api_port_in_rendered_document() {
        let config = AppConfig {
            http_api_port: 9725,
            xxl_job_prefix_path: "/job-admin".into(),
            ..Default::default()
        };
        let html = render_document(include_str!("../../doc/open-api.md"), &config);
        assert!(html.contains("POST /job-admin/api/registry"));
        assert!(html.contains("http://127.0.0.1:9725/ratch/v1/job/create"));
        assert!(html.contains("<table>"));
        assert!(html.contains("<pre><code"));
        assert!(html.contains("href=\"#section-"));
        assert!(!html.contains("/xxl-job-admin/api/"));
    }
}
