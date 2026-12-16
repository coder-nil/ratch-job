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

// LangSwitch and MoreSetting in the pinned console distribution.
const LANG: &str = r#"V(s,{value:Ce(t),"onUpdate:value":[i[0]||(i[0]=l=>An(t)?t.value=l:null),Ce(o)],"rail-style":Ce(n)},{checked:ve(()=>i[1]||(i[1]=[dt("EN")])),unchecked:ve(()=>i[2]||(i[2]=[dt("中")])),_:1},8,["value","rail-style","onUpdate:value"])"#;
const LANG_SEGMENTS: &str = r#"_e("div",{class:"console-lang",role:"group","aria-label":t.value?"界面语言":"Interface language"},[[true,"中文","zh"],[false,"EN","en"]].map(([selected,label,lang])=>_e("button",{type:"button",lang,"aria-label":selected?"中文":"English","aria-pressed":t.value===selected,onClick:()=>{if(t.value!==selected)o(selected)}},label)))"#;
const MENU_STATE: &str =
    r#"return{webResources:t,options:[{label:a("passwordpanel.reset_password")"#;
const MENU_PROPS: &str = r#"V(l,{options:e.options,onSelect:e.handleSelect,size:"medium"},{default:ve(()=>[_e("span",_G,"#;
const MENU_TRIGGER: &str = r#"V(l,{options:e.options,onSelect:e.handleSelect,size:"medium",trigger:"click",placement:"bottom-end",class:"console-account-menu",onUpdateShow:open=>e.accountMenuOpen=open,nodeProps:option=>option.key==="logout"?{"data-account-action":"logout"}:{}},{default:ve(()=>[_e("button",{class:"console-account-trigger",type:"button","aria-label":vf.current.value==="zh"?"账号菜单":"Account menu","aria-haspopup":"menu","aria-expanded":e.accountMenuOpen},"#;

// This server embeds the console distribution, not its Vue source. Match only
// the new-task handler and panel in JobListPage.vue from the pinned 0.1.12 build.
// If either anchor changes, serve the original entry rather than a partial patch.
const CREATE: &str = "w=function(){s.value={mode:Yr,...o},i.value=!0}";
const PANEL: &str = concat!(
    r#"yr(V(Ce(yZ),{title:q.value,submitDisabled:Z.value,onClose:J,onSubmit:he},{default:ve(()=>["#,
    r#"V(K4,{ref_key:"jobDetailRef",ref:H,model:s.value,appList:h.value},null,8,["model","appList"])]),"#,
    r#"_:1},8,["title","submitDisabled"]),[[Wo,i.value]])"#
);

// AppDetail and AppListPage in the pinned console distribution.
const APP_FORM: &str = r#"V(f,{path:"registerType",label:Ce(n)("app.registerType")}"#;
const APP_SUBMIT: &str = "instanceAddrs:S};qa.updateApp(_)";

pub(crate) fn entry() -> Option<&'static str> {
    static SCRIPT: OnceLock<Option<String>> = OnceLock::new();
    SCRIPT
        .get_or_init(|| {
            let original = get_embedded_file(UPSTREAM_ENTRY)?;
            let script = patch(std::str::from_utf8(&original.data).ok()?)?;
            let script = patch_opendoc(patch_executor_access(patch_header(patch_overview(script))));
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
    if original.matches(CREATE).count() != 1 || original.matches(PANEL).count() != 1 {
        return None;
    }
    let panel = include_str!("task_drawer.js")
        .trim()
        .replace("__TASK_FORM__", PANEL);
    Some(
        original
            .replacen(
                CREATE,
                "w=function(){s.value={mode:Yr,...o,openInTaskDrawer:!0},i.value=!0}",
                1,
            )
            .replacen(PANEL, &panel, 1),
    )
}

fn patch_overview(mut script: String) -> String {
    if script.matches(HOME).count() == 1 {
        script = script.replacen(HOME, OVERVIEW, 1);
        script.push_str(concat!("\n;", include_str!("task_overview.js")));
    }
    script
}

fn patch_header(mut script: String) -> String {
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

// Insert the route and side-menu entry together in the pinned Vue bundle.
fn patch_opendoc(script: String) -> String {
    const ROUTE: &str =
        r#"{path:"/manage/about",name:"manage about",meta:{title:wt("menu.about")},component:FX}"#;
    const MENU: &str = r#"{name:wt("menu.about"),path:"/manage/about"}"#;
    if script.matches(ROUTE).count() != 1 || script.matches(MENU).count() != 1 {
        return script;
    }
    let route = r#"{path:"/manage/opendoc",name:"manage opendoc",meta:{title:"OpenDoc"},component:{render(){return _e("iframe",{class:"console-opendoc",src:"/ratchjob/opendoc",title:"OpenDoc",sandbox:"allow-same-origin"})}}}"#;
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
    fn patches_the_pinned_console_distribution() {
        let script = entry().expect("task drawer anchors must match the embedded console");
        assert_eq!(script.matches("openInTaskDrawer:!0").count(), 1);
        assert_eq!(script.matches("class: 'task-create-drawer'").count(), 1);
        assert_eq!(script.matches(PANEL).count(), 2);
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
        assert!(!script.contains(LANG));
        assert!(!script.contains(MENU_PROPS));
        assert_eq!(script.matches(LANG_SEGMENTS).count(), 1);
        assert_eq!(script.matches(MENU_TRIGGER).count(), 1);
        assert_eq!(script.matches("accountMenuOpen:N(!1)").count(), 1);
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
        assert_eq!(script.matches(r#"path:"/manage/opendoc""#).count(), 2);
        assert!(script
            .contains(r#"src:"/ratchjob/opendoc",title:"OpenDoc",sandbox:"allow-same-origin""#));
        assert!(script
            .contains(r#"path:"/manage/appmonitor"},{name:"OpenDoc",path:"/manage/opendoc"}"#));
    }

    #[test]
    fn rejects_missing_and_ambiguous_anchors() {
        assert!(patch(CREATE).is_none());
        assert!(patch(&format!("{CREATE}{PANEL}{PANEL}")).is_none());
    }
}
