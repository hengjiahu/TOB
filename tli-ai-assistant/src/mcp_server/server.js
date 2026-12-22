'use strict';

const readline = require('readline');
const { TOOL_DEFINITIONS, executeTool } = require('./tools');

const SERVER_INFO = {
  name: 'tli-ai-assistant-mcp',
  version: '0.1.0'
};

/**
 * Handle a single JSON-RPC 2.0 request object.
 * @param {object} req
 * @returns {Promise<object|null>}
 */
async function handleJsonRpcRequest(req) {
  if (!req || req.jsonrpc !== '2.0' || !req.method) {
    return {
      jsonrpc: '2.0',
      id: req && req.id !== undefined ? req.id : null,
      error: { code: -32600, message: 'Invalid Request' }
    };
  }

  // Notifications have no id and expect no response
  if (req.id === undefined || req.id === null) {
    return null;
  }

  try {
    switch (req.method) {
      case 'initialize':
        return {
          jsonrpc: '2.0',
          id: req.id,
          result: {
            protocolVersion: '2024-11-05',
            capabilities: { tools: {} },
            serverInfo: SERVER_INFO
          }
        };
      case 'ping':
        return { jsonrpc: '2.0', id: req.id, result: {} };
      case 'tools/list':
        return {
          jsonrpc: '2.0',
          id: req.id,
          result: { tools: TOOL_DEFINITIONS }
        };
      case 'tools/call': {
        const params = req.params || {};
        const output = await executeTool(params.name, params.arguments || {});
        return {
          jsonrpc: '2.0',
          id: req.id,
          result: {
            content: [
              {
                type: 'text',
                text: JSON.stringify(output, null, 2)
              }
            ]
          }
        };
      }
      default:
        return {
          jsonrpc: '2.0',
          id: req.id,
          error: { code: -32601, message: `Method not found: ${req.method}` }
        };
    }
  } catch (err) {
    return {
      jsonrpc: '2.0',
      id: req.id,
      error: { code: -32000, message: err.message }
    };
  }
}

function startStdioServer() {
  const rl = readline.createInterface({
    input: process.stdin,
    crlfDelay: Infinity
  });

  rl.on('line', async (line) => {
    const trimmed = line.trim();
    if (!trimmed) return;
    let parsed;
    try {
      parsed = JSON.parse(trimmed);
    } catch (e) {
      process.stdout.write(
        JSON.stringify({
          jsonrpc: '2.0',
          id: null,
          error: { code: -32700, message: 'Parse error' }
        }) + '\n'
      );
      return;
    }

    const response = await handleJsonRpcRequest(parsed);
    if (response) {
      process.stdout.write(JSON.stringify(response) + '\n');
    }
  });
}

if (require.main === module) {
  startStdioServer();
}

module.exports = {
  handleJsonRpcRequest,
  startStdioServer
};
