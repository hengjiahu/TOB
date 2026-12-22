'use strict';

const affixParser = require('./affix_parser');
const ocrAdapter = require('./ocr_adapter');

module.exports = {
  ...affixParser,
  ...ocrAdapter
};
