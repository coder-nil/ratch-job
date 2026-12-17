// Renderer for the pinned console bundle. The upstream component still owns
// the form model, validation, CAPTCHA requests, authentication and redirects.
function renderConsoleLogin(state) {
  const t = (key) => this.$t(key);
  const zh = this.$i18n.locale === 'zh';
  const text = (chinese, english) => zh ? chinese : english;
  const heading = text('登录控制台', 'Sign in to the console');
  const refresh = text('刷新验证码', 'Refresh verification code');

  const field = (path, label, options = {}, onEnter = () => {}) => {
    const id = `console-login-${path}`;
    return V(Sa, { path, label, labelProps: { for: id } }, {
      default: () => V(Zn, {
        value: state.model[path],
        'onUpdate:value': (value) => { state.model[path] = value; },
        ...options,
        inputProps: { id, name: path, 'aria-required': 'true', ...options.inputProps },
        onKeydown: Ut((event) => event.preventDefault(), ['enter']),
        onKeyup: Ut((event) => { if (!event.isComposing) onEnter(); }, ['enter']),
      }),
    });
  };

  const diagram = _e('svg', {
    class: 'login-diagram', viewBox: '0 0 400 220', 'aria-hidden': 'true', focusable: 'false',
  }, [
    _e('path', {
      d: 'M0 36H400 M0 110H400 M0 184H400 M80 0V220 M200 0V220 M320 0V220',
      stroke: '#85a6d0', 'stroke-opacity': '.2', 'stroke-dasharray': '3 5',
    }),
    _e('path', {
      d: 'M132 110H179 Q200 110 200 89V57 Q200 36 221 36H286 M200 110H286 M132 110H179 Q200 110 200 131V163 Q200 184 221 184H286',
      fill: 'none', stroke: '#729bd3', 'stroke-width': '1.6',
    }),
    _e('circle', { cx: 200, cy: 110, r: 5, fill: '#8bb9ff' }),
    _e('rect', { x: 28, y: 70, width: 104, height: 80, rx: 10, fill: '#214772', stroke: '#729bd3' }),
    _e('path', {
      d: 'M80 91v20m-11 0h22m-11 0v9m-11-9v9m22-9v9',
      fill: 'none', stroke: '#c2dcff', 'stroke-width': 2, 'stroke-linecap': 'round',
    }),
    ...[[80, 91], [69, 120], [80, 120], [91, 120]].map(([cx, cy]) =>
      _e('circle', { cx, cy, r: 3.5, fill: '#c2dcff' })),
    ...[36, 110, 184].map((y) => _e('g', { transform: `translate(286 ${y - 23})` }, [
      _e('rect', { width: 68, height: 46, rx: 8, fill: '#193655', stroke: '#729bd3' }),
      _e('path', { d: 'M17 17h22m-22 6h15m-15 6h22', stroke: '#c2dcff', 'stroke-width': '1.5', 'stroke-linecap': 'round' }),
      _e('circle', { cx: 50, cy: 23, r: 3, fill: '#8bb9ff' }),
    ])),
  ]);

  return _e('main', { class: 'console-login', lang: zh ? 'zh-CN' : 'en', 'aria-labelledby': 'console-login-title' }, [
    _e('div', { class: 'login-shell' }, [
      _e('div', { class: 'login-brand-panel' }, [
        _e('div', { class: 'login-wordmark' }, 'RATCH-JOB'),
        _e('div', { class: 'login-brand-copy' }, [
          _e('p', { class: 'login-brand-title' }, text('分布式任务调度', 'Distributed job scheduling')),
          _e('p', { class: 'login-brand-detail' }, text('兼容 XXL-JOB 协议，统一管理任务和执行器。', 'Manage jobs and executors with XXL-JOB protocol compatibility.')),
        ]),
        diagram,
      ]),
      _e('div', { class: 'login-form-panel' }, [
        _e('div', { class: 'login-form-content' }, [
          _e('h1', { id: 'console-login-title' }, heading),
          _e('p', { class: 'login-intro' }, text('使用账号和密码登录。', 'Enter your username and password.')),
          V(_a, { class: 'login-form', model: state.model, rules: state.rules }, {
            default: () => [
              field('username', t('user.username'), {
                inputProps: { autocomplete: 'username', autocapitalize: 'none', spellcheck: false },
                placeholder: text('请输入用户名', 'Enter your username'),
              }),
              field('password', t('login.password'), {
                type: 'password', inputProps: { autocomplete: 'current-password' },
                placeholder: text('请输入密码', 'Enter your password'),
              }, () => { if (!state.captcha_visible) state.submit(); }),
              state.captcha_visible ? _e('div', { class: 'login-captcha' }, [
                field('captcha', text('验证码', 'Verification code'), {
                  inputProps: { autocomplete: 'off', autocapitalize: 'characters', spellcheck: false },
                  placeholder: text('请输入验证码', 'Enter the code'),
                }, state.submit),
                _e('button', {
                  type: 'button', class: 'login-captcha-refresh', title: refresh,
                  'aria-label': refresh, onClick: state.gen_captcha,
                }, [
                  _e('img', { src: state.captcha_img, alt: '' }),
                  _e('svg', { width: 16, height: 16, viewBox: '0 0 20 20', 'aria-hidden': 'true' }, [
                    _e('path', { d: 'M16.5 4v4h-4M16 8a6 6 0 1 0 .1 4', fill: 'none', stroke: 'currentColor', 'stroke-width': 1.5, 'stroke-linecap': 'round', 'stroke-linejoin': 'round' }),
                  ]),
                ]),
              ]) : null,
              _e('button', { type: 'button', class: 'login-submit', onClick: state.submit }, text('登录', 'Sign in')),
            ],
          }),
        ]),
      ]),
    ]),
  ]);
}
