pub(crate) const LOGIN: &str = "/login";
pub(crate) const FORBIDDEN: &str = "/forbidden";
pub(crate) const DOC_CONTENT: &str = "/docs/content";

// The first column is the route in the pinned console distribution.
pub(crate) const PAGES: &[(&str, &str)] = &[
    ("/manage/index", "/"),
    ("/p/login", LOGIN),
    ("/404", "/404"),
    ("/nopermission", FORBIDDEN),
    ("/manage/app", "/executors"),
    ("/manage/job", "/jobs"),
    ("/manage/job/task", "/jobs/runs"),
    ("/manage/task/latest", "/runs"),
    ("/manage/user", "/users"),
    ("/manage/namespace", "/namespaces"),
    ("/manage/cluster", "/cluster"),
    ("/manage/appmonitor", "/monitoring"),
    ("/manage/about", "/about"),
    ("/manage/opendoc", "/docs"),
];

pub(crate) fn legacy_target(path: &str) -> Option<&'static str> {
    if path == "/ratchjob" {
        return Some("/");
    }
    let unprefixed = path
        .strip_prefix("/ratchjob")
        .filter(|suffix| suffix.starts_with('/'))
        .unwrap_or(path);
    match unprefixed {
        "/index" | "/index.html" | "/manage" | "/manage/" => Some("/"),
        "/" if path != "/" => Some("/"),
        "/opendoc" => Some(DOC_CONTENT),
        _ => PAGES
            .iter()
            .find_map(|&(old, new)| (old == unprefixed && path != new).then_some(new)),
    }
}
