'use strict';

const { runOcrParserTests } = require('./ocr_parser.test');
const { runCalculatorTests } = require('./calculator.test');
const { runMcpServerTests } = require('./mcp_server.test');

async function main() {
  const suites = [
    ['OCR & Affix Parser', runOcrParserTests],
    ['Damage Multiplier Calculator', runCalculatorTests],
    ['MCP JSON-RPC Server', runMcpServerTests]
  ];

  let passed = 0;
  for (const [name, fn] of suites) {
    try {
      await fn();
      console.log(`PASS: ${name}`);
      passed += 1;
    } catch (err) {
      console.error(`FAIL: ${name}`);
      console.error(err);
      process.exitCode = 1;
    }
  }

  console.log(`\nSummary: ${passed}/${suites.length} test suites passed.`);
}

main();
