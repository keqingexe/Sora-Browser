'use strict';

/**
 * electron-builder afterPack hook:
 * Hardens the Electron binary with `@electron/fuses` to block `--inspect`,
 * `ELECTRON_RUN_AS_NODE`, `NODE_OPTIONS`, and enforce ASAR integrity validation.
 */

const fs = require('node:fs');
const path = require('node:path');
const { flipFuses, FuseVersion, FuseV1Options } = require('@electron/fuses');

exports.default = async function afterPack(context) {
  const { appOutDir, electronPlatformName, packager } = context;
  const exeName = packager.appInfo.productFilename;

  let binaryPath = '';
  if (electronPlatformName === 'win32') {
    binaryPath = path.join(appOutDir, `${exeName}.exe`);
  } else if (electronPlatformName === 'darwin') {
    binaryPath = path.join(appOutDir, `${exeName}.app`);
  } else {
    // Linux executable name matches package.json executableName or name
    const candidates = [
      path.join(appOutDir, packager.executableName || 'vellum-browser-desktop'),
      path.join(appOutDir, exeName),
      path.join(appOutDir, 'vellum-browser-desktop'),
    ];
    binaryPath = candidates.find((p) => fs.existsSync(p)) || candidates[0];
  }

  if (!fs.existsSync(binaryPath)) {
    console.warn(`[Vellum Fuses] Binary not found at ${binaryPath}, skipping fuse hardening.`);
    return;
  }

  console.log(`[Vellum Fuses] Applying security fuses to ${binaryPath} ...`);
  await flipFuses(binaryPath, {
    version: FuseVersion.V1,
    [FuseV1Options.RunAsNode]: false,
    [FuseV1Options.EnableCookieEncryption]: true,
    [FuseV1Options.EnableNodeOptionsEnvironmentVariable]: false,
    [FuseV1Options.EnableNodeCliInspectArguments]: false,
    [FuseV1Options.EnableEmbeddedAsarIntegrityValidation]: true,
    [FuseV1Options.OnlyLoadAppFromAsar]: true,
  });
  console.log('[Vellum Fuses] Electron binary hardened successfully.');
};
