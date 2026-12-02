'use strict';

/**
 * Vellum Browser Multi-Layer Code Protection Pipeline
 * 1. Obfuscates Electron main-process modules with `javascript-obfuscator`
 * 2. Compiles them into V8 binary bytecode (`.jsc`) via `bytenode` (using Electron's V8)
 * 3. Replaces original `.cjs` sources with 2-line bytecode loaders inside `build-protected/`
 * 4. Obfuscates preload scripts and React UI JS bundles (`ui/dist` -> `build-protected/ui-dist`)
 */

const fs = require('node:fs');
const path = require('node:path');
const bytenode = require('bytenode');
const JavaScriptObfuscator = require('javascript-obfuscator');

const ELECTRON_DIR = path.resolve(__dirname, '..');
const OUT_DIR = path.join(ELECTRON_DIR, 'build-protected');
const UI_DIST_SRC = path.resolve(ELECTRON_DIR, '..', 'ui', 'dist');
const UI_DIST_OUT = path.join(OUT_DIR, 'ui-dist');

const BYTECODE_MODULES = [
  'main.cjs',
  'privacy.cjs',
  'crxInstaller.cjs',
  'mediaScript.cjs',
];

const OBFUSCATED_ONLY_MODULES = [
  'preload.cjs',
  'tabPreload.cjs',
  'extensionPreload.cjs',
];

const STATIC_HTML_FILES = [
  'mediaPopover.html',
  'downloadsPopover.html',
];

const OBFUSCATOR_OPTIONS = {
  compact: true,
  controlFlowFlattening: true,
  controlFlowFlatteningThreshold: 0.65,
  deadCodeInjection: false,
  debugProtection: false,
  disableConsoleOutput: false,
  identifierNamesGenerator: 'hexadecimal',
  renameGlobals: false,
  rotateStringArray: true,
  selfDefending: false,
  shuffleStringArray: true,
  splitStrings: true,
  splitStringsChunkLength: 10,
  stringArray: true,
  stringArrayEncoding: ['rc4'],
  stringArrayThreshold: 0.75,
  target: 'node',
  unicodeEscapeSequence: false,
};

const UI_OBFUSCATOR_OPTIONS = {
  ...OBFUSCATOR_OPTIONS,
  controlFlowFlattening: false,
  stringArrayEncoding: ['base64'],
  target: 'browser',
};

function copyDirRecursive(src, dest) {
  fs.mkdirSync(dest, { recursive: true });
  for (const entry of fs.readdirSync(src, { withFileTypes: true })) {
    const srcPath = path.join(src, entry.name);
    const destPath = path.join(dest, entry.name);
    if (entry.isDirectory()) {
      copyDirRecursive(srcPath, destPath);
    } else {
      fs.copyFileSync(srcPath, destPath);
    }
  }
}

async function run() {
  if (!fs.existsSync(UI_DIST_SRC)) {
    throw new Error(`UI dist directory not found at ${UI_DIST_SRC}. Run "npm run build" inside ui/ first.`);
  }

  console.log('[Vellum Protect] Cleaning build-protected/ ...');
  fs.rmSync(OUT_DIR, { recursive: true, force: true });
  fs.mkdirSync(OUT_DIR, { recursive: true });

  // 1. Obfuscate + Compile Main-Process Modules to V8 Bytecode (.jsc)
  for (const file of BYTECODE_MODULES) {
    const srcPath = path.join(ELECTRON_DIR, file);
    const tempObfPath = path.join(OUT_DIR, `__tmp_${file}`);
    const baseName = file.replace(/\.cjs$/, '');
    const jscOutPath = path.join(OUT_DIR, `${baseName}.jsc`);
    const loaderOutPath = path.join(OUT_DIR, file);

    console.log(`[Vellum Protect] Obfuscating & compiling ${file} -> ${baseName}.jsc ...`);
    const rawCode = fs.readFileSync(srcPath, 'utf8');
    const obfuscated = JavaScriptObfuscator.obfuscate(rawCode, OBFUSCATOR_OPTIONS).getObfuscatedCode();
    fs.writeFileSync(tempObfPath, obfuscated, 'utf8');

    await bytenode.compileFile({
      filename: tempObfPath,
      output: jscOutPath,
      electron: true,
      compileAsModule: true,
    });

    fs.rmSync(tempObfPath, { force: true });
    fs.writeFileSync(
      loaderOutPath,
      `'use strict';\nrequire('bytenode');\nmodule.exports = require('./${baseName}.jsc');\n`,
      'utf8'
    );
  }

  // 2. Obfuscate Preload Modules (renderer/preload context)
  for (const file of OBFUSCATED_ONLY_MODULES) {
    const srcPath = path.join(ELECTRON_DIR, file);
    const destPath = path.join(OUT_DIR, file);
    console.log(`[Vellum Protect] Obfuscating preload ${file} ...`);
    const rawCode = fs.readFileSync(srcPath, 'utf8');
    const obfuscated = JavaScriptObfuscator.obfuscate(rawCode, OBFUSCATOR_OPTIONS).getObfuscatedCode();
    fs.writeFileSync(destPath, obfuscated, 'utf8');
  }

  // 3. Copy Static Popover HTML & Icons/Assets
  for (const htmlFile of STATIC_HTML_FILES) {
    fs.copyFileSync(path.join(ELECTRON_DIR, htmlFile), path.join(OUT_DIR, htmlFile));
  }
  const assetsSrc = path.join(ELECTRON_DIR, 'assets');
  if (fs.existsSync(assetsSrc)) {
    copyDirRecursive(assetsSrc, path.join(OUT_DIR, 'assets'));
  }

  // 4. Copy & Obfuscate React UI dist JS bundles (zero sourcemaps)
  console.log('[Vellum Protect] Protecting React UI bundles ...');
  copyDirRecursive(UI_DIST_SRC, UI_DIST_OUT);
  const uiAssetsDir = path.join(UI_DIST_OUT, 'assets');
  if (fs.existsSync(uiAssetsDir)) {
    for (const entry of fs.readdirSync(uiAssetsDir)) {
      const fullPath = path.join(uiAssetsDir, entry);
      if (entry.endsWith('.map')) {
        fs.rmSync(fullPath, { force: true });
      } else if (entry.endsWith('.js')) {
        const jsCode = fs.readFileSync(fullPath, 'utf8');
        const obfJs = JavaScriptObfuscator.obfuscate(jsCode, UI_OBFUSCATOR_OPTIONS).getObfuscatedCode();
        fs.writeFileSync(fullPath, obfJs, 'utf8');
      }
    }
  }

  console.log('[Vellum Protect] Protection pipeline completed successfully.');
}

run().catch((err) => {
  console.error('[Vellum Protect] Failed:', err);
  process.exit(1);
});
