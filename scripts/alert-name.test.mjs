import assert from 'node:assert/strict';
import test from 'node:test';

const { alertName } = await import('../web/src/pages/monitors/alertName.ts');

test("an alert's name shows its group's values", () => {
  assert.equal(alertName('Disk almost full on {{host.name}}', 'host:web-1'), 'Disk almost full on web-1');
  assert.equal(alertName('{{ image.name }} in {{kube_cluster_name.name}}', 'kube_cluster_name:shop-eu,image:shop/api:1.2'), 'shop/api:1.2 in shop-eu');
});

test('what the group lacks stays as written', () => {
  assert.equal(alertName('Errors on {{service.name}}', '*'), 'Errors on {{service.name}}');
  assert.equal(alertName('Plain name', 'host:web-1'), 'Plain name');
});
