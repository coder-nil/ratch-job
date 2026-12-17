// Replacement render expression for JobListPage.vue in web-dist 0.1.12.
// dd = Naive UI NDrawer, V = Vue createVNode. All actions reuse the original form.
V(dd, {
  show: i.value,
  width: 'min(760px, 100vw)',
  class: 'job-form-drawer',
  'aria-label': q.value,
  maskClosable: false,
  closeOnEsc: false,
  'onUpdate:show': visible => { if (!visible) J(); }
}, {
  default: () => [__TASK_FORM__]
}, 8, ['show', 'aria-label', 'onUpdate:show'])
