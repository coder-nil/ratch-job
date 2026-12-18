use crate::web_config::console_paths;
use ratchjob_web_dist_wrap::get_embedded_file;
use std::sync::OnceLock;

pub(crate) const ASSET_DIR: &str = "ratchjob/assets/";
// Keep the patched entry and its lazy dependencies in the same directory so
// their relative imports cannot resolve to the cached upstream entry.
pub(crate) const PATCHED_ASSET_DIR: &str = "ratchjob/assets/console-v1/";
pub(crate) const UPSTREAM_ENTRY: &str = "ratchjob/assets/index-aa881da6.js";
pub(crate) const PATCHED_ENTRY: &str = "ratchjob/assets/console-v1/index-aa881da6.js";

// Only IndexPage is replaced; About has its own renderer in the distribution.
const HOME: &str = r#"const BX=Hn(OX,[["render",MX],["__scopeId","data-v-9fcf5222"]]);"#;
const OVERVIEW: &str = r#"const BX=Hn(OX,[["render",function(){return _e("ratch-task-overview",{locale:this.$i18n.locale,key:this.$i18n.locale})}],["__scopeId","data-v-9fcf5222"]]);"#;

// The login component in the pinned distribution, including setup and render.
const LOGIN_COMPONENT_START: &str = "const xre=Se({setup(){const{t:e}=Fn(),t=il();";
const LOGIN_COMPONENT_END: &str =
    r#"const Tre=Hn(xre,[["render",Ere],["__scopeId","data-v-11b80397"]]),"#;

// Console header, LangSwitch and MoreSetting in the pinned distribution.
const HEADER_TITLE: &str = r#"_e("div",{class:"sider-header"},"RATCH-JOB",-1)"#;
const CONSOLE_TITLE: &str = r#"_e("div",{class:"sider-header"},"控制台",-1)"#;
const LANG: &str = r#"V(s,{value:Ce(t),"onUpdate:value":[i[0]||(i[0]=l=>An(t)?t.value=l:null),Ce(o)],"rail-style":Ce(n)},{checked:ve(()=>i[1]||(i[1]=[dt("EN")])),unchecked:ve(()=>i[2]||(i[2]=[dt("中")])),_:1},8,["value","rail-style","onUpdate:value"])"#;
const LANG_SEGMENTS: &str = r#"_e("div",{class:"console-lang",role:"group","aria-label":t.value?"界面语言":"Interface language"},[[true,"中文","zh"],[false,"EN","en"]].map(([selected,label,lang])=>_e("button",{type:"button",lang,"aria-label":selected?"中文":"English","aria-pressed":t.value===selected,onClick:()=>{if(t.value!==selected)o(selected)}},label)))"#;
const MENU_STATE: &str =
    r#"return{webResources:t,options:[{label:a("passwordpanel.reset_password")"#;
const MENU_PROPS: &str = r#"V(l,{options:e.options,onSelect:e.handleSelect,size:"medium"},{default:ve(()=>[_e("span",_G,"#;
const MENU_TRIGGER: &str = r#"V(l,{options:e.options,onSelect:e.handleSelect,size:"medium",trigger:"click",placement:"bottom-end",class:"console-account-menu",onUpdateShow:open=>e.accountMenuOpen=open,nodeProps:option=>option.key==="logout"?{"data-account-action":"logout"}:{}},{default:ve(()=>[_e("button",{class:"console-account-trigger",type:"button","aria-label":vf.current.value==="zh"?"账号菜单":"Account menu","aria-haspopup":"menu","aria-expanded":e.accountMenuOpen},"#;

// This server embeds the console distribution, not its Vue source. Wrap only
// the shared JobListPage.vue panel from the pinned 0.1.12 build. If the anchor
// changes, serve the original entry rather than a partial patch.
const PANEL: &str = concat!(
    r#"yr(V(Ce(yZ),{title:q.value,submitDisabled:Z.value,onClose:J,onSubmit:he},{default:ve(()=>["#,
    r#"V(K4,{ref_key:"jobDetailRef",ref:H,model:s.value,appList:h.value},null,8,["model","appList"])]),"#,
    r#"_:1},8,["title","submitDisabled"]),[[Wo,i.value]])"#
);

// AppDetail and AppListPage in the pinned console distribution.
const APP_FORM: &str = r#"V(f,{path:"registerType",label:Ce(n)("app.registerType")}"#;
const APP_SUBMIT: &str = "instanceAddrs:S};qa.updateApp(_)";

// Only the cross-job history page should use the execution-records label.
const EXECUTION_RECORDS_LABEL: &str = r#"task_latest_list:"最近任务执行记录""#;
const EXECUTION_RECORDS_TITLE: &str =
    r#"_e("div",Cne,[_e("span",null,Ue(Ce(t)("menu.job_task_list")),1)])"#;

pub(crate) fn entry() -> Option<&'static str> {
    static SCRIPT: OnceLock<Option<String>> = OnceLock::new();
    SCRIPT
        .get_or_init(|| {
            let original = get_embedded_file(UPSTREAM_ENTRY)?;
            let script = patch(std::str::from_utf8(&original.data).ok()?)?;
            let script = patch_opendoc(patch_executor_access(patch_header(patch_overview(script))));
            let script = patch_login(script);
            let script = patch_routes(patch_execution_records(script))?.replacen(
                r#"namespace_management:"命名空间管理""#,
                r#"namespace_management:"命名空间""#,
                1,
            );
            // Vite's preload URLs are root-relative; resolve them alongside
            // the imports, which are already relative to the entry script.
            Some(script.replace(
                &format!(r#""{ASSET_DIR}"#),
                &format!(r#""{PATCHED_ASSET_DIR}"#),
            ))
        })
        .as_deref()
}

fn patch(original: &str) -> Option<String> {
    if original.matches(PANEL).count() != 1 {
        return None;
    }
    let panel = include_str!("task_drawer.js")
        .trim()
        .replace("__TASK_FORM__", PANEL);
    Some(original.replacen(PANEL, &panel, 1))
}

fn patch_overview(mut script: String) -> String {
    if script.matches(HOME).count() == 1 {
        script = script.replacen(HOME, OVERVIEW, 1);
        script.push_str(concat!("\n;", include_str!("task_overview.js")));
    }
    script
}

fn patch_login(mut script: String) -> String {
    if script.matches(LOGIN_COMPONENT_START).count() != 1
        || script.matches(LOGIN_COMPONENT_END).count() != 1
    {
        return script;
    }
    let start = script.find(LOGIN_COMPONENT_START).unwrap();
    let end = script.find(LOGIN_COMPONENT_END).unwrap();
    if start < end {
        script.replace_range(
            start..end + LOGIN_COMPONENT_END.len(),
            concat!(
                include_str!("console_login.js"),
                "const Tre=Se({setup:setupConsoleLogin,render:renderConsoleLogin}),"
            ),
        );
    }
    script
}

fn patch_header(mut script: String) -> String {
    if script.matches(HEADER_TITLE).count() == 1 {
        script = script.replacen(HEADER_TITLE, CONSOLE_TITLE, 1);
    }
    if script.matches(LANG).count() == 1 {
        script = script.replacen(LANG, LANG_SEGMENTS, 1);
    }
    if script.matches(MENU_STATE).count() == 1 && script.matches(MENU_PROPS).count() == 1 {
        script = script.replacen(
            MENU_STATE,
            &MENU_STATE.replacen("return{", "return{accountMenuOpen:N(!1),", 1),
            1,
        );
        script = script.replacen(MENU_PROPS, MENU_TRIGGER, 1);
    }
    script
}

fn patch_execution_records(script: String) -> String {
    if script.matches(EXECUTION_RECORDS_LABEL).count() != 1
        || script.matches(EXECUTION_RECORDS_TITLE).count() != 1
    {
        return script;
    }
    script
        .replacen(EXECUTION_RECORDS_LABEL, r#"task_latest_list:"执行记录""#, 1)
        .replacen(
            EXECUTION_RECORDS_TITLE,
            &EXECUTION_RECORDS_TITLE.replace("menu.job_task_list", "menu.task_latest_list"),
            1,
        )
}

fn patch_routes(mut script: String) -> Option<String> {
    const BASE: &str = r#"history:$te("/ratchjob")"#;
    const HOME_REDIRECT: &str = r#"{path:"/",redirect:"/manage/index"},"#;
    if script.matches(BASE).count() != 1 || script.matches(HOME_REDIRECT).count() != 1 {
        return None;
    }
    script = script
        .replacen(BASE, r#"history:$te("/")"#, 1)
        .replacen(HOME_REDIRECT, "", 1)
        .replace(r#""/ratchjob/404""#, r#""/404""#)
        .replace("\"/p/login?", &format!("\"{}?", console_paths::LOGIN));
    for &(old, new) in console_paths::PAGES {
        if old != new {
            script = script.replace(&format!("\"{old}\""), &format!("\"{new}\""));
        }
    }
    Some(script)
}

// Insert the route and side-menu entry together in the pinned Vue bundle.
fn patch_opendoc(script: String) -> String {
    const ROUTE: &str =
        r#"{path:"/manage/about",name:"manage about",meta:{title:wt("menu.about")},component:FX}"#;
    const MENU: &str = r#"{name:wt("menu.about"),path:"/manage/about"}"#;
    if script.matches(ROUTE).count() != 1 || script.matches(MENU).count() != 1 {
        return script;
    }
    let route = format!(
        r#"{{path:"/manage/opendoc",name:"manage opendoc",meta:{{title:"OpenDoc"}},component:{{render(){{return _e("iframe",{{class:"console-opendoc",src:"{}",title:"OpenDoc",sandbox:"allow-same-origin"}})}}}}}}"#,
        console_paths::DOC_CONTENT
    );
    let menu = r#"{name:"OpenDoc",path:"/manage/opendoc"}"#;
    script
        .replacen(ROUTE, &format!("{route},{ROUTE}"), 1)
        .replacen(MENU, &format!("{menu},{MENU}"), 1)
}

fn patch_executor_access(script: String) -> String {
    if script.matches(APP_FORM).count() != 1 || script.matches(APP_SUBMIT).count() != 1 {
        return script;
    }
    let field = include_str!("executor_access_form.js").trim();
    script
        .replacen(APP_FORM, &format!("{field},{APP_FORM}"), 1)
        .replacen(
            APP_SUBMIT,
            "instanceAddrs:S,accessToken:s.value.clearAccessToken?\"\":s.value.accessToken||void 0};qa.updateApp(_)",
            1,
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renames_the_namespace_menu_and_page_title() {
        let script = entry().expect("embedded console bundle");
        assert_eq!(
            script.matches(r#"namespace_management:"命名空间""#).count(),
            1
        );
        assert!(!script.contains(r#"namespace_management:"命名空间管理""#));
    }

    #[test]
    fn patches_the_pinned_console_distribution() {
        let script = entry().expect("task drawer anchors must match the embedded console");
        assert_eq!(script.matches("class: 'job-form-drawer'").count(), 1);
        assert!(script.contains(&format!("default: () => [{PANEL}]")));
        assert_eq!(script.matches(PANEL).count(), 1);
    }

    #[test]
    fn replaces_only_the_embedded_home_render() {
        let script = entry().expect("embedded console bundle");
        assert!(!script.contains(HOME));
        assert_eq!(script.matches(OVERVIEW).count(), 1);
        assert!(script.contains("customElements.define('ratch-task-overview'"));
        assert!(script.contains(r#"["render",PX],["__scopeId","data-v-cb1d58ab"]"#));
        assert!(script.contains(r#"meta:{title:wt("menu.index")},component:BX"#));
    }

    #[test]
    fn patches_only_the_console_header_controls() {
        let script = entry().expect("embedded console bundle");
        assert!(!script.contains(HEADER_TITLE));
        assert_eq!(script.matches(CONSOLE_TITLE).count(), 1);
        assert!(!script.contains(LANG));
        assert!(!script.contains(MENU_PROPS));
        assert_eq!(script.matches(LANG_SEGMENTS).count(), 1);
        assert_eq!(script.matches(MENU_TRIGGER).count(), 1);
        assert_eq!(script.matches("accountMenuOpen:N(!1)").count(), 1);
    }

    #[test]
    fn installs_the_login_component_with_on_demand_captcha() {
        let script = entry().expect("embedded console bundle");
        assert!(!script.contains(LOGIN_COMPONENT_START));
        assert!(!script.contains(LOGIN_COMPONENT_END));
        assert!(
            script.contains("const Tre=Se({setup:setupConsoleLogin,render:renderConsoleLogin})")
        );
        assert!(script.contains(r#"path:"/login",name:"login",meta:{title:"login"},component:Tre"#));
        assert_eq!(
            patch_login(LOGIN_COMPONENT_START.to_owned()),
            LOGIN_COMPONENT_START
        );
    }

    #[test]
    fn renames_the_cross_job_execution_records_menu_and_page_title() {
        let script = entry().expect("embedded console bundle");
        assert!(!script.contains(EXECUTION_RECORDS_LABEL));
        assert!(!script.contains(EXECUTION_RECORDS_TITLE));
        assert!(script.contains(r#"task_latest_list:"执行记录""#));
        assert!(script
            .contains(r#"_e("div",Cne,[_e("span",null,Ue(Ce(t)("menu.task_latest_list")),1)])"#));
        assert!(script.contains(r#"job_task_list:"任务实例列表""#));
        assert_eq!(
            patch_execution_records(EXECUTION_RECORDS_LABEL.to_owned()),
            EXECUTION_RECORDS_LABEL
        );
    }

    #[test]
    fn preloads_lazy_dependencies_alongside_the_patched_entry() {
        let script = entry().expect("patched entry");
        for name in [
            "NamespaceListPage-1b0d147a.js",
            "NamespaceListPage-111f3af3.css",
            "AppMonitor-1a7b8d23.js",
            "AppMonitor-16587244.css",
        ] {
            assert!(script.contains(&format!(r#""{PATCHED_ASSET_DIR}{name}""#)));
            assert!(!script.contains(&format!(r#""{ASSET_DIR}{name}""#)));
        }
    }

    #[test]
    fn patches_the_executor_access_field_and_submission_together() {
        let script = entry().expect("embedded console bundle");
        assert_eq!(
            script
                .matches("clearAccessToken?\"\":s.value.accessToken||void 0")
                .count(),
            1
        );
        assert_eq!(script.matches("path: 'accessToken'").count(), 1);
        assert_eq!(patch_executor_access(APP_FORM.to_owned()), APP_FORM);
    }

    #[test]
    fn adds_opendoc_to_the_console_routes_and_the_system_menu() {
        let script = entry().expect("embedded console bundle");
        assert_eq!(script.matches(r#"path:"/docs""#).count(), 2);
        assert!(
            script.contains(r#"src:"/docs/content",title:"OpenDoc",sandbox:"allow-same-origin""#)
        );
        assert!(script.contains(r#"path:"/monitoring"},{name:"OpenDoc",path:"/docs"}"#));
    }

    #[test]
    fn uses_root_history_and_canonical_page_paths() {
        let script = entry().expect("embedded console bundle");
        assert!(script.contains(r#"history:$te("/")"#));
        assert!(script.contains(r#"{path:"/",name:"manage index""#));
        assert!(script.contains(r#"Sd.push("/login?redirect_url=""#));
        for &(old, new) in console_paths::PAGES {
            assert!(script.contains(&format!(r#"path:"{new}""#)), "{new}");
            if old != new {
                assert!(!script.contains(&format!(r#""{old}""#)), "{old}");
            }
        }
    }

    #[test]
    fn rejects_missing_and_ambiguous_anchors() {
        assert!(patch("").is_none());
        assert!(patch(&format!("{PANEL}{PANEL}")).is_none());
    }
}
