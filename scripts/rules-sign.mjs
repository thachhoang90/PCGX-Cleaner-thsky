#!/usr/bin/env node
// Tạo khóa và ký bộ luật của PCGX Cleaner bằng ed25519. Chỉ dùng thư viện có sẵn của Node.
//
//   node scripts/rules-sign.mjs keygen <tệp-khóa-riêng.private.pem>
//       Tạo cặp khóa. Khóa riêng lưu vào tệp chỉ định (giữ ngoài kho, không gửi ai).
//       Khóa công khai ghi vào rules/update-pubkey.txt để đưa lên kho.
//   node scripts/rules-sign.mjs sign <tệp-khóa-riêng.private.pem> rules/windows.json [rules/macos.json ...]
//       Ký từng tệp, ghi chữ ký ra <tệp>.sig cạnh tệp đó.
//   node scripts/rules-sign.mjs verify rules/windows.json [...]
//       Kiểm chữ ký bằng khóa công khai trong rules/update-pubkey.txt.

import { generateKeyPairSync, createPrivateKey, createPublicKey, sign, verify } from "node:crypto";
import { readFileSync, writeFileSync, existsSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const PUBKEY = join(ROOT, "rules", "update-pubkey.txt");
// Tiền tố DER cố định của khóa công khai ed25519 dạng SPKI, theo sau là 32 byte khóa.
const SPKI_PREFIX = Buffer.from("302a300506032b6570032100", "hex");

function fail(msg) {
  console.error(msg);
  process.exit(1);
}

function readPubkey() {
  const line = readFileSync(PUBKEY, "utf8")
    .split(/\r?\n/)
    .map((l) => l.trim())
    .find((l) => l && !l.startsWith("#"));
  if (!line) fail("rules/update-pubkey.txt chưa có khóa công khai. Chạy keygen trước.");
  const raw = Buffer.from(line, "base64");
  if (raw.length !== 32) fail("Khóa công khai trong rules/update-pubkey.txt không đúng 32 byte.");
  return createPublicKey({ key: Buffer.concat([SPKI_PREFIX, raw]), format: "der", type: "spki" });
}

const [cmd, ...args] = process.argv.slice(2);

if (cmd === "keygen") {
  const out = args[0];
  if (!out) fail("Cần đường dẫn lưu khóa riêng, ví dụ ~/pcgx-rules.private.pem");
  if (existsSync(out)) fail(`${out} đã có, không ghi đè.`);
  const { publicKey, privateKey } = generateKeyPairSync("ed25519");
  writeFileSync(out, privateKey.export({ type: "pkcs8", format: "pem" }), { mode: 0o600 });
  const raw = publicKey.export({ type: "spki", format: "der" }).subarray(SPKI_PREFIX.length);
  const header = readFileSync(PUBKEY, "utf8")
    .split(/\r?\n/)
    .filter((l) => l.startsWith("#"))
    .join("\n");
  writeFileSync(PUBKEY, `${header}\n${raw.toString("base64")}\n`);
  console.log(`Đã lưu khóa riêng vào ${out}. Giữ tệp này ngoài kho và sao lưu cẩn thận.`);
  console.log("Đã ghi khóa công khai vào rules/update-pubkey.txt. Đưa tệp này lên kho rồi đóng gói lại app.");
} else if (cmd === "sign") {
  const [keyFile, ...files] = args;
  if (!keyFile || files.length === 0) fail("Cách dùng: sign <khóa-riêng.pem> <tệp luật> [...]");
  const key = createPrivateKey(readFileSync(keyFile));
  for (const f of files) {
    const data = readFileSync(f);
    JSON.parse(data.toString("utf8")); // dừng nếu tệp hỏng
    writeFileSync(`${f}.sig`, sign(null, data, key).toString("base64") + "\n");
    console.log(`Đã ký ${f}`);
  }
} else if (cmd === "verify") {
  const pub = readPubkey();
  let bad = 0;
  for (const f of args) {
    const ok = verify(null, readFileSync(f), pub, Buffer.from(readFileSync(`${f}.sig`, "utf8").trim(), "base64"));
    console.log(`${ok ? "Khớp" : "KHÔNG khớp"}: ${f}`);
    if (!ok) bad++;
  }
  process.exit(bad ? 1 : 0);
} else {
  fail("Lệnh: keygen | sign | verify. Xem đầu tệp để biết cách dùng.");
}
