const MINOR_UNIT_FACTOR = 100n;

export function parseMinorUnits(value: string): number | null {
  const normalized = value.trim();
  if (normalized.length > 18) return null;
  const match = /^(-?)(\d+)(?:[.,](\d{1,2}))?$/.exec(normalized);
  if (!match) return null;

  const whole = BigInt(match[2]);
  const fraction = BigInt((match[3] ?? "").padEnd(2, "0") || "0");
  const absoluteMinor = whole * MINOR_UNIT_FACTOR + fraction;
  const minor = match[1] === "-" ? -absoluteMinor : absoluteMinor;
  if (minor > BigInt(Number.MAX_SAFE_INTEGER) || minor < BigInt(Number.MIN_SAFE_INTEGER)) return null;
  return Number(minor);
}

export function formatMinorUnits(value: number): string {
  if (!Number.isSafeInteger(value)) return "";
  const minor = BigInt(value);
  const sign = minor < 0n ? "-" : "";
  const absolute = minor < 0n ? -minor : minor;
  const whole = absolute / MINOR_UNIT_FACTOR;
  const fraction = String(absolute % MINOR_UNIT_FACTOR).padStart(2, "0");
  return `${sign}${whole}.${fraction}`;
}
