// Validates every rule pack in rules/ against rules/rules.schema.json.
// The Rust build runs stricter checks too (src-tauri/src/rules/model.rs);
// this one gives editors and CI a fast, schema-level answer.
//
// Usage: node scripts/validate-rules.mjs [rules-dir]

import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import Ajv2020 from 'ajv/dist/2020.js';
import { parse } from 'yaml';

const here = fileURLToPath(new URL('.', import.meta.url));
const schemaPath = join(here, '..', 'rules', 'rules.schema.json');

export function makeValidator() {
  const ajv = new Ajv2020({ allErrors: true, strict: false });
  return ajv.compile(JSON.parse(readFileSync(schemaPath, 'utf8')));
}

/** Validates one pack's YAML text. Returns a list of error messages. */
export function validatePack(name, text, validate = makeValidator()) {
  let data;
  try {
    data = parse(text);
  } catch (error) {
    return [`${name}: not valid YAML: ${error.message}`];
  }
  if (validate(data)) return [];
  return validate.errors.map((e) => {
    const index = e.instancePath.split('/')[1];
    const id = index !== undefined && data?.[index]?.id ? ` (rule '${data[index].id}')` : '';
    return `${name}${id}: ${e.instancePath || '/'} ${e.message}`;
  });
}

function packsIn(dir) {
  const out = [];
  for (const entry of readdirSync(dir)) {
    const path = join(dir, entry);
    if (statSync(path).isDirectory()) out.push(...packsIn(path));
    else if (entry.endsWith('.yaml')) out.push(path);
  }
  return out;
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  const dir = process.argv[2] ?? join(here, '..', 'rules');
  const validate = makeValidator();
  const errors = [];
  const ids = new Map();
  const packs = packsIn(dir);
  for (const path of packs) {
    const name = relative(dir, path).replaceAll('\\', '/');
    const text = readFileSync(path, 'utf8');
    errors.push(...validatePack(name, text, validate));
    for (const rule of parse(text) ?? []) {
      if (ids.has(rule?.id)) errors.push(`${name}: id '${rule.id}' is also used in ${ids.get(rule.id)}`);
      else ids.set(rule?.id, name);
    }
  }
  if (errors.length) {
    console.error(errors.join('\n'));
    console.error(`\n${errors.length} problem(s) in ${packs.length} pack(s).`);
    process.exit(1);
  }
  console.log(`${packs.length} pack(s), ${ids.size} rule(s): all valid.`);
}
