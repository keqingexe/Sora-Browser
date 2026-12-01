'use strict';

const fs = require('node:fs');
const http = require('node:http');
const https = require('node:https');
const path = require('node:path');
const zlib = require('node:zlib');

const CHROME_USER_AGENT =
  'Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36';
const ZIP_LOCAL_HEADER_SIG = Buffer.from([0x50, 0x4b, 0x03, 0x04]);

/**
 * Extracts a 32-character Chrome Web Store extension ID (`a-p`) from a URL or raw ID.
 */
function extractExtensionId(rawInput) {
  if (typeof rawInput !== 'string') return null;
  const trimmed = rawInput.trim();
  if (!trimmed) return null;
  const match = trimmed.match(/[a-p]{32}/i);
  return match ? match[0].toLowerCase() : null;
}

/**
 * Downloads a remote resource into a Buffer while following HTTP 3xx redirects.
 */
function downloadBufferWithRedirects(url, maxRedirects = 8) {
  return new Promise((resolve, reject) => {
    const client = url.startsWith('http://') ? http : https;
    const req = client.get(
      url,
      {
        headers: {
          'User-Agent': CHROME_USER_AGENT,
          Accept: '*/*',
        },
      },
      (res) => {
        const status = res.statusCode || 0;
        if ([301, 302, 303, 307, 308].includes(status) && res.headers.location) {
          res.resume();
          if (maxRedirects <= 0) {
            reject(new Error('Çok fazla yönlendirme (redirect) oluştu.'));
            return;
          }
          const nextUrl = new URL(res.headers.location, url).toString();
          downloadBufferWithRedirects(nextUrl, maxRedirects - 1).then(resolve, reject);
          return;
        }

        if (status === 204) {
          res.resume();
          reject(new Error('Eklenti bulunamadı veya Chrome Web Mağazası tarafından sağlanmadı (HTTP 204).'));
          return;
        }

        if (status < 200 || status >= 300) {
          res.resume();
          reject(new Error(`CRX indirilemedi (HTTP ${status}).`));
          return;
        }

        const chunks = [];
        res.on('data', (chunk) => chunks.push(chunk));
        res.on('end', () => resolve(Buffer.concat(chunks)));
        res.on('error', reject);
      }
    );

    req.setTimeout(30_000, () => {
      req.destroy(new Error('CRX indirme isteği zaman aşımına uğradı.'));
    });
    req.on('error', reject);
  });
}

/**
 * Strips CRX2/CRX3 header bytes by locating the standard ZIP `PK\x03\x04` signature.
 */
function stripCrxHeaderToZip(crxBuffer) {
  const zipOffset = crxBuffer.indexOf(ZIP_LOCAL_HEADER_SIG);
  if (zipOffset < 0) {
    throw new Error('İndirilen dosya geçerli bir CRX/ZIP paketi değil.');
  }
  return crxBuffer.subarray(zipOffset);
}

/**
 * Pure Node.js ZIP extractor using Central Directory + `zlib.inflateRawSync`.
 * Zero external dependencies and fully compatible with CRX data-descriptor streams.
 */
function extractZipBuffer(zipBuffer, destDir) {
  // Locate End of Central Directory (EOCD: 0x06054b50) scanning backwards
  let eocdOffset = -1;
  const minOffset = Math.max(0, zipBuffer.length - 65_557);
  for (let i = zipBuffer.length - 22; i >= minOffset; i -= 1) {
    if (zipBuffer.readUInt32LE(i) === 0x06054b50) {
      eocdOffset = i;
      break;
    }
  }
  if (eocdOffset < 0) {
    throw new Error('ZIP merkez dizini (EOCD) bulunamadı.');
  }

  const totalEntries = zipBuffer.readUInt16LE(eocdOffset + 10);
  const centralDirOffset = zipBuffer.readUInt32LE(eocdOffset + 16);

  const destRoot = path.resolve(destDir);
  fs.mkdirSync(destRoot, { recursive: true });

  let cursor = centralDirOffset;
  for (let i = 0; i < totalEntries; i += 1) {
    if (cursor + 46 > zipBuffer.length || zipBuffer.readUInt32LE(cursor) !== 0x02014b50) {
      break;
    }

    const compressionMethod = zipBuffer.readUInt16LE(cursor + 10);
    const compressedSize = zipBuffer.readUInt32LE(cursor + 20);
    const fileNameLen = zipBuffer.readUInt16LE(cursor + 28);
    const extraLen = zipBuffer.readUInt16LE(cursor + 30);
    const commentLen = zipBuffer.readUInt16LE(cursor + 32);
    const localHeaderOffset = zipBuffer.readUInt32LE(cursor + 42);

    const relName = zipBuffer
      .subarray(cursor + 46, cursor + 46 + fileNameLen)
      .toString('utf8')
      .replace(/\\/g, '/');

    cursor += 46 + fileNameLen + extraLen + commentLen;

    if (!relName || relName.startsWith('/') || relName.includes('..')) {
      continue;
    }

    const outPath = path.resolve(destRoot, relName);
    if (!outPath.startsWith(destRoot + path.sep) && outPath !== destRoot) {
      continue;
    }

    if (relName.endsWith('/')) {
      fs.mkdirSync(outPath, { recursive: true });
      continue;
    }

    if (
      localHeaderOffset + 30 > zipBuffer.length ||
      zipBuffer.readUInt32LE(localHeaderOffset) !== 0x04034b50
    ) {
      continue;
    }

    const localNameLen = zipBuffer.readUInt16LE(localHeaderOffset + 26);
    const localExtraLen = zipBuffer.readUInt16LE(localHeaderOffset + 28);
    const dataStart = localHeaderOffset + 30 + localNameLen + localExtraLen;
    const dataEnd = dataStart + compressedSize;
    if (dataEnd > zipBuffer.length) {
      throw new Error(`ZIP içeriği bozuk: ${relName}`);
    }

    const rawData = zipBuffer.subarray(dataStart, dataEnd);
    let fileContent;
    if (compressionMethod === 0) {
      fileContent = rawData;
    } else if (compressionMethod === 8) {
      fileContent = zlib.inflateRawSync(rawData);
    } else {
      throw new Error(`Desteklenmeyen ZIP sıkıştırma yöntemi (${compressionMethod}): ${relName}`);
    }

    fs.mkdirSync(path.dirname(outPath), { recursive: true });
    fs.writeFileSync(outPath, fileContent);
  }
}

/**
 * Downloads a CRX from the Chrome Web Store, strips the CRX2/CRX3 header,
 * and extracts the extension into `userData/extensions/<extensionId>`.
 */
async function downloadAndExtractCrx(rawInput, userDataDir) {
  const extensionId = extractExtensionId(rawInput);
  if (!extensionId) {
    throw new Error('Geçerli bir Chrome Web Mağazası URL\'si veya 32 karakterli eklenti ID\'si girin.');
  }

  const crxUrl = `https://clients2.google.com/service/update2/crx?response=redirect&prodversion=130.0.0.0&acceptformat=crx2,crx3&x=id%3D${extensionId}%26uc`;
  const crxBuffer = await downloadBufferWithRedirects(crxUrl);
  const zipBuffer = stripCrxHeaderToZip(crxBuffer);

  const extDir = path.join(userDataDir, 'extensions', extensionId);
  fs.rmSync(extDir, { recursive: true, force: true });
  extractZipBuffer(zipBuffer, extDir);

  const manifestPath = path.join(extDir, 'manifest.json');
  if (!fs.existsSync(manifestPath)) {
    fs.rmSync(extDir, { recursive: true, force: true });
    throw new Error('Çıkarılan CRX paketinde manifest.json bulunamadı.');
  }

  let manifest = {};
  try {
    manifest = JSON.parse(fs.readFileSync(manifestPath, 'utf8'));
  } catch {
    // Ignore JSON parse fallback
  }

  return { extensionId, extDir, manifest };
}

module.exports = {
  extractExtensionId,
  downloadAndExtractCrx,
};
