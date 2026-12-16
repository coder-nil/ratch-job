// Mounted by the embedded console's existing home route.
(() => {
  const zh = {
    title: '任务统计', subtitle: '查看任务配置与最近 24 小时的执行情况。', refresh: '刷新数据',
    jobs: '任务总数', runs: '近 24 小时执行', rate: '执行成功率', rateHint: '成功次数 ÷ 已结束次数',
    breakdown: '执行状态', recent: '最近执行', history: '查看执行历史', loading: '正在加载统计…',
    error: '部分统计未能加载，请刷新重试。', empty: '最近 24 小时没有执行记录。', job: '任务',
    SUCCESS: '成功', FAIL: '失败', RUNNING: '运行中', INIT: '待执行'
  };
  const en = {
    title: 'Task overview', subtitle: 'Job configuration and executions in the last 24 hours.', refresh: 'Refresh data',
    jobs: 'Total jobs', runs: 'Executions in 24 hours', rate: 'Success rate', rateHint: 'Successes ÷ completed executions',
    breakdown: 'Execution status', recent: 'Recent executions', history: 'View execution history', loading: 'Loading statistics…',
    error: 'Some statistics could not load. Refresh to try again.', empty: 'No executions in the last 24 hours.', job: 'Job',
    SUCCESS: 'Succeeded', FAIL: 'Failed', RUNNING: 'Running', INIT: 'Pending'
  };
  const statuses = ['SUCCESS', 'FAIL', 'RUNNING'];

  async function query(resource, params, signal) {
    const url = `/ratchjob/api/console/v1/${resource}?${new URLSearchParams(params)}`;
    const response = await fetch(url, { signal, cache: 'no-store' });
    if (response.headers.get('no-login') === '1') {
      location.assign(`/ratchjob/p/login?redirect_url=${encodeURIComponent(location.pathname + location.search)}`);
      throw new Error('Session expired');
    }
    if (!response.ok) throw new Error(`HTTP ${response.status}`);
    const body = await response.json();
    if (!body.success || !Number.isSafeInteger(body.data?.totalCount)) throw new Error('Invalid statistics response');
    return body.data;
  }

  class RatchTaskOverview extends HTMLElement {
    connectedCallback() {
      const english = this.getAttribute('locale')?.startsWith('en');
      this.copy = english ? en : zh;
      this.numbers = new Intl.NumberFormat(english ? 'en' : 'zh-CN');
      this.dates = new Intl.DateTimeFormat(english ? 'en' : 'zh-CN', { dateStyle: 'short', timeStyle: 'short' });
      const t = this.copy;
      this.innerHTML = `
        <header class="task-overview-header">
          <div><h1>${t.title}</h1><p>${t.subtitle}</p></div>
          <button type="button">${t.refresh}</button>
        </header>
        <p class="task-overview-message" role="status"></p>
        <dl class="task-overview-metrics">
          <div><dt>${t.jobs}</dt><dd data-metric="jobs">—</dd></div>
          <div><dt>${t.runs}</dt><dd data-metric="runs">—</dd></div>
          <div><dt>${t.rate}</dt><dd data-metric="rate">—</dd><dd class="task-overview-hint">${t.rateHint}</dd></div>
        </dl>
        <div class="task-overview-detail">
          <section><h2>${t.breakdown}</h2><ul class="task-overview-statuses">
            ${statuses.map(status => `<li data-status="${status}"><span>${t[status]}</span><strong>—</strong><div aria-hidden="true"><i></i></div></li>`).join('')}
          </ul></section>
          <section><div class="task-overview-section-head"><h2>${t.recent}</h2><a href="/ratchjob/manage/task/latest">${t.history}</a></div>
            <ul class="task-overview-recent"></ul>
          </section>
        </div>`;
      this.querySelector('button').onclick = () => this.refresh();
      this.refresh();
    }

    disconnectedCallback() { this.request?.abort(); }

    async refresh() {
      this.request?.abort();
      const controller = new AbortController();
      this.request = controller;
      const button = this.querySelector('button');
      const message = this.querySelector('[role="status"]');
      button.disabled = true;
      message.textContent = this.copy.loading;
      const timeout = setTimeout(() => controller.abort(), 15000);
      const end = Math.floor(Date.now() / 1000);
      const window = { startTriggerTime: end - 86400, endTriggerTime: end, pageNo: 1 };
      const history = params => query('job/task/latest-history', { ...window, ...params }, controller.signal);
      const results = await Promise.allSettled([
        query('job/list', { pageNo: 1, pageSize: 1 }, controller.signal),
        history({ pageSize: 5 }),
        ...statuses.map(status => history({ status, pageSize: 0 }))
      ]);
      clearTimeout(timeout);
      if (!this.isConnected || this.request !== controller) return;
      const [jobs, runs, ...counts] = results.map(result => result.value);
      const [success, fail] = counts;
      const completed = success && fail ? success.totalCount + fail.totalCount : 0;
      const metric = (key, value) => { this.querySelector(`[data-metric="${key}"]`).textContent = value; };
      const count = value => value ? this.numbers.format(value.totalCount) : '—';
      metric('jobs', count(jobs));
      metric('runs', count(runs));
      metric('rate', completed ? `${(success.totalCount / completed * 100).toFixed(1)}%` : '—');
      statuses.forEach((status, index) => {
        const row = this.querySelector(`li[data-status="${status}"]`);
        row.querySelector('strong').textContent = count(counts[index]);
        const ratio = runs?.totalCount ? (counts[index]?.totalCount ?? 0) / runs.totalCount : 0;
        row.querySelector('i').style.width = `${Math.min(100, ratio * 100)}%`;
      });
      this.renderRecent(runs?.list);
      message.textContent = results.some(result => result.status === 'rejected') ? this.copy.error : '';
      button.disabled = false;
    }

    renderRecent(list) {
      const recent = this.querySelector('.task-overview-recent');
      recent.replaceChildren();
      if (!Array.isArray(list)) return;
      if (!list.length) {
        const empty = document.createElement('li');
        empty.className = 'task-overview-empty';
        empty.textContent = this.copy.empty;
        recent.append(empty);
        return;
      }
      for (const run of list) {
        const li = document.createElement('li');
        const name = document.createElement('strong');
        name.textContent = `${this.copy.job} #${run.jobId}${run.appName ? ` · ${run.appName}` : ''}`;
        const status = document.createElement('span');
        status.dataset.status = run.status;
        status.textContent = this.copy[run.status] || '—';
        const time = document.createElement('time');
        if (run.triggerTime) {
          const date = new Date(run.triggerTime * 1000);
          time.dateTime = date.toISOString();
          time.textContent = this.dates.format(date);
        }
        li.append(name, status, time);
        recent.append(li);
      }
    }
  }

  customElements.define('ratch-task-overview', RatchTaskOverview);
})();
