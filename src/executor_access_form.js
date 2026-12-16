V(f, {path: 'accessToken', label: vf.current.value === 'zh' ? '访问密钥' : 'Access token'}, {
    default: () => {
        const zh = vf.current.value === 'zh';
        const model = e.model;
        const status = model.hasAccessToken
            ? (zh ? '已设置专用密钥' : 'Custom token configured')
            : (zh ? '使用服务端全局密钥' : 'Uses the server default token');
        if (a.value) return [_e('span', null, status)];
        const copyToken = async () => {
            try {
                await globalThis.navigator.clipboard.writeText(model.accessToken || '');
                window.$message?.success(zh ? '访问密钥已复制' : 'Access token copied');
            } catch (_) {
                window.$message?.error(zh ? '复制失败，请手动复制' : 'Copy failed; copy it manually');
            }
        };
        return [_e('div', {style: {width: '100%'}}, [
            V(d, {
                type: 'text',
                maxlength: 512,
                value: model.accessToken || '',
                showPassword: true,
                disabled: !!model.clearAccessToken,
                inputProps: {autocomplete: 'off', autocapitalize: 'off', spellcheck: false, 'aria-label': zh ? '访问密钥' : 'Access token'},
                placeholder: model.hasAccessToken
                    ? (zh ? '留空则保留现有密钥' : 'Leave blank to keep the current token')
                    : (zh ? '选填，留空使用服务端全局密钥' : 'Optional; leave blank to use the server default'),
                'onUpdate:value': value => { model.accessToken = value; },
                onKeydown: Ut(cn(() => {}, ['prevent']), ['enter'])
            }, {
                suffix: () => V(m, {
                    text: true,
                    type: 'primary',
                    onClick: () => {
                        const alphabet = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz';
                        const bytes = new Uint8Array(64);
                        let token;
                        do {
                            token = '';
                            while (token.length < 64) {
                                globalThis.crypto.getRandomValues(bytes);
                                for (const byte of bytes) {
                                    // Discard the incomplete range to avoid modulo bias.
                                    if (byte >= 256 - (256 % alphabet.length)) continue;
                                    token += alphabet[byte % alphabet.length];
                                    if (token.length === 64) break;
                                }
                            }
                        } while (!/[A-Z]/.test(token) || !/[a-z]/.test(token));
                        model.clearAccessToken = false;
                        model.accessToken = token;
                    }
                }, {default: () => zh ? '随机生成' : 'Generate'})
            }),
            model.hasAccessToken && model.accessToken ? V(m, {
                text: true,
                style: {marginTop: '8px'},
                onClick: copyToken
            }, {default: () => zh ? '复制访问密钥' : 'Copy access token'}) : null,
            model.hasAccessToken ? V(m, {
                text: true,
                type: model.clearAccessToken ? 'primary' : 'default',
                style: {marginTop: '8px'},
                'aria-pressed': !!model.clearAccessToken,
                onClick: () => {
                    model.clearAccessToken = !model.clearAccessToken;
                    model.accessToken = '';
                }
            }, {default: () => model.clearAccessToken
                ? (zh ? '取消清除' : 'Undo clear')
                : (zh ? '清除专用密钥' : 'Clear custom token')}) : null
        ])];
    }
})
