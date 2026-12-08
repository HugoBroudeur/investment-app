/** Display helpers for decimal strings from the backend (UK formatting). */

const gbp = new Intl.NumberFormat("en-GB", { style: "currency", currency: "GBP" });
const num = new Intl.NumberFormat("en-GB", { maximumFractionDigits: 6 });

export const money = (s: string | null | undefined) => (s == null ? "—" : gbp.format(Number(s)));
export const signedMoney = (s: string | null | undefined) => (s == null ? "—" : (Number(s) > 0 ? "+" : "") + gbp.format(Number(s)));
export const pct = (s: string | null | undefined) => (s == null ? "—" : `${Number(s).toFixed(1)}%`);
export const signedPct = (s: string | null | undefined) => (s == null ? "—" : `${Number(s) > 0 ? "+" : ""}${Number(s).toFixed(1)}%`);
export const units = (s: string | null | undefined) => (s == null ? "—" : num.format(Number(s)));

export function price(amount: string | null, currency: string | null) {
  if (amount == null) return "—";
  const n = Number(amount);
  if (currency === "GBX") return `${num.format(n)}p`;
  if (currency === "GBP") return new Intl.NumberFormat("en-GB", { style: "currency", currency: "GBP", maximumFractionDigits: 4 }).format(n);
  return `${num.format(n)} ${currency ?? ""}`;
}

/** 2026-11-27 → 27 Nov 2026 */
export function date(s: string | null | undefined) {
  if (!s) return "—";
  const d = new Date(`${s}T00:00:00`);
  return isNaN(d.getTime()) ? s : d.toLocaleDateString("en-GB", { day: "numeric", month: "short", year: "numeric" });
}

/** Days between a date and today. */
export function ageDays(s: string | null | undefined) {
  if (!s) return null;
  return Math.floor((Date.now() - new Date(`${s}T00:00:00`).getTime()) / 86400000);
}

/** Tone of a gain: data-tone attribute value. */
export const tone = (s: string | null | undefined) => (s == null || Number(s) === 0 ? undefined : Number(s) > 0 ? "gain" : "loss");
