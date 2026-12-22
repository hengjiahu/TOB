'use strict';

const assert = require('assert/strict');
const { handleJsonRpcRequest } = require('../src/mcp_server/server');

async function runMcpServerTests() {
  // 1. initialize
  const initRes = await handleJsonRpcRequest({
    jsonrpc: '2.0',
    id: 1,
    method: 'initialize',
    params: {}
  });
  assert.equal(initRes.result.serverInfo.name, 'tli-ai-assistant-mcp');

  // 2. tools/list
  const listRes = await handleJsonRpcRequest({
    jsonrpc: '2.0',
    id: 2,
    method: 'tools/list'
  });
  const toolNames = listRes.result.tools.map((t) => t.name);
  assert.ok(toolNames.includes('parse_item_tooltip'));
  assert.ok(toolNames.includes('estimate_build_dps'));
  assert.ok(toolNames.includes('compare_gear_swap'));
  assert.ok(toolNames.includes('get_season_info'));

  // 3. tools/call -> get_season_info
  const seasonRes = await handleJsonRpcRequest({
    jsonrpc: '2.0',
    id: 3,
    method: 'tools/call',
    params: { name: 'get_season_info', arguments: {} }
  });
  const seasonPayload = JSON.parse(seasonRes.result.content[0].text);
  assert.ok(seasonPayload.season);
  assert.ok(seasonPayload.updated_at);
  assert.ok(seasonPayload.affix_pattern_count >= 10);

  // 4. unknown method returns JSON-RPC -32601
  const errRes = await handleJsonRpcRequest({
    jsonrpc: '2.0',
    id: 4,
    method: 'nonexistent/method'
  });
  assert.equal(errRes.error.code, -32601);
}

module.exports = { runMcpServerTests };
