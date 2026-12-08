import { For, Show, createResource, createSignal } from "solid-js";
import { css } from "styled-system/css";
import { api, errText, type Provider, type Settings } from "./api";
import { themePref } from "./themePref";
import { THEMES } from "./themes";
import { Badge, Button, Input, Note, NumberField, Panel, Select } from "./ui";
import { field, mono, mutedSmall, row, spacer } from "./ui/styles";

/** keyPage: where a free key is got (opened in the default browser). */
const INFO: Record<string, { site: string; keyPage: string; env: string; about: string }> = {
  alpha_vantage: {
    site: "alphavantage.co",
    keyPage: "https://www.alphavantage.co/support/#api-key",
    env: "ALPHAVANTAGE_API_KEY",
    about: "Free plan: about 25 requests a day, the whole price history (weekly and monthly). LSE symbols end in .LON (e.g. VWRL.LON).",
  },
  eodhd: {
    site: "eodhd.com",
    keyPage: "https://eodhd.com/register",
    env: "EODHD_API_KEY",
    about: "Free plan: 20 calls a day, London prices of the last year, dividends included (no card needed). LSE symbols end in .LSE.",
  },
  fmp: {
    site: "financialmodelingprep.com",
    keyPage: "https://site.financialmodelingprep.com/register",
    env: "FMP_API_KEY",
    about: "Free plan: 250 calls a day, but no London prices (checked Nov 2026): it finds LSE listings, so it does the ticker lookups and keeps the others' calls for prices.",
  },
};

const ui = {
  page: css({ display: "flex", flexDirection: "column", gap: "2.5", maxW: "900px" }),
  provider: css({ display: "grid", gridTemplateColumns: "minmax(0, 1fr) minmax(0, 1fr)", gap: "3", "@media (max-width: 900px)": { gridTemplateColumns: "1fr" } }),
};

function keyBadge(p: Provider) {
  if (p.key === "keychain") return <Badge tone="okOutline">key saved</Badge>;
  if (p.key === "environment") return <Badge tone="warnOutline" title={`from ${INFO[p.id]?.env}`}>key from env</Badge>;
  return <Badge tone="dangerOutline">no key</Badge>;
}

function ProviderPanel(props: { p: Provider; onChange: (s: Settings) => void; onLimits: (day: number, min: number | null) => void }) {
  const [key, setKey] = createSignal("");
  const [error, setError] = createSignal("");
  const [busy, setBusy] = createSignal(false);
  const [test, setTest] = createSignal<{ ok: boolean; message: string } | null>(null);
  const info = () => INFO[props.p.id];
  const runTest = async () => {
    setBusy(true);
    setTest(null);
    try {
      setTest(await api.testApiKey(props.p.id));
    } catch (e) {
      setTest({ ok: false, message: errText(e) });
    } finally {
      setBusy(false);
    }
  };
  const act = async (f: () => Promise<Settings>) => {
    setBusy(true);
    setError("");
    try {
      props.onChange(await f());
      setKey("");
    } catch (e) {
      setError(errText(e));
    } finally {
      setBusy(false);
    }
  };
  return (
    <Panel title={props.p.name} extra={keyBadge(props.p)}>
      <span class={mutedSmall}>
        {info()?.about}
        <Show when={props.p.first_for.length}>{" "}Asked first for {props.p.first_for.join(" and ")}.</Show>
      </span>
      <div class={ui.provider}>
        <div class={css({ display: "flex", flexDirection: "column", gap: "1.5" })}>
          <label class={field}>
            <span>API key</span>
            <form class={row} onSubmit={(e) => { e.preventDefault(); act(() => api.setApiKey(props.p.id, key())); }}>
              <Input type="password" autocomplete="off" value={key()} onInput={(e) => setKey(e.currentTarget.value)}
                placeholder={props.p.key === "none" ? "paste your key" : "paste a new key to replace it"} class={css({ flex: "1" })} />
              <Button type="submit" variant="solid" disabled={busy() || !key().trim()}>Save</Button>
            </form>
            <small>Saved in the system keychain (KWallet / Secret Service), never in a file. Without one, <span class={mono}>{info()?.env}</span> is used.</small>
          </label>
          <div class={row}>
            <Show when={info()}>
              {(i) => (
                <Button size="sm" variant={props.p.key === "none" ? "solid" : "outline"} title={`Opens ${i().keyPage} in your browser`}
                  onClick={() => api.openUrl(i().keyPage).catch((e) => setError(errText(e)))}>
                  {props.p.key === "none" ? "Get a free key" : "Get a new key"} on {i().site} ↗
                </Button>
              )}
            </Show>
            <Show when={props.p.key !== "none" && props.p.implemented}>
              <Button size="sm" disabled={busy()} onClick={runTest} title="Sends one request with this key (counts in the API budget)">Test key · 1 call</Button>
            </Show>
            <Show when={props.p.key === "keychain"}>
              <Button size="sm" variant="ghost" disabled={busy()} onClick={() => act(() => api.clearApiKey(props.p.id))}>Remove the saved key</Button>
            </Show>
          </div>
          <Show when={test()}>{(t) => t().ok ? <Note>{t().message}</Note> : <Note tone="danger">{t().message}</Note>}</Show>
          <Show when={error()}><Note tone="danger">{error()}</Note></Show>
        </div>
        <div class={css({ display: "flex", flexDirection: "column", gap: "1.5" })}>
          <span class={css({ fontSize: "xs", color: "fg.muted" })}>API budget (check your plan's limits on the provider's site)</span>
          <div class={row}>
            <NumberField label="Calls per day" value={props.p.calls_per_day} min={1} max={1000000} onBlurOnly width="6rem" onChange={(v) => props.onLimits(v ?? props.p.default_calls_per_day, props.p.calls_per_minute)} />
            <NumberField label="per minute" value={props.p.calls_per_minute} min={0} max={10000} optional onBlurOnly placeholder="none" onChange={(v) => props.onLimits(props.p.calls_per_day, v)} />
          </div>
          <Show when={props.p.calls_per_day !== props.p.default_calls_per_day || props.p.calls_per_minute !== props.p.default_calls_per_minute}>
            <div><Button size="sm" variant="ghost" onClick={() => props.onLimits(props.p.default_calls_per_day, props.p.default_calls_per_minute)}>
              Reset to {props.p.default_calls_per_day}/day{props.p.default_calls_per_minute ? `, ${props.p.default_calls_per_minute}/min` : ""}
            </Button></div>
          </Show>
        </div>
      </div>
    </Panel>
  );
}

export default function SettingsView(props: { onSaved: (s: Settings) => void }) {
  const [error, setError] = createSignal("");
  const [settings, { mutate }] = createResource(() => api.getSettings().catch((e) => { setError(errText(e)); return null; }));
  const changed = (s: Settings) => {
    mutate(s);
    props.onSaved(s);
  };
  const save = async (limits?: { provider: string; day: number; min: number | null }) => {
    const s = settings()!;
    setError("");
    try {
      changed(await api.updateSettings({
        limits: s.providers.map((p) =>
          limits?.provider === p.id
            ? { provider: p.id, calls_per_day: limits.day, calls_per_minute: limits.min }
            : { provider: p.id, calls_per_day: p.calls_per_day, calls_per_minute: p.calls_per_minute }),
      }));
    } catch (e) {
      setError(errText(e));
    }
  };

  return (
    <div class={ui.page}>
      <h2 class={css({ fontSize: "lg", fontWeight: "bold", m: "0" })}>Settings</h2>
      <Show when={error()}><Note tone="danger">{error()}</Note></Show>
      <Show when={settings()}>
        {(s) => (
          <>
            <Panel title="Market data providers">
              <span class={mutedSmall}>
                Every provider with a key is used, each within its own daily budget: there is none to choose. Each kind of request asks the
                provider best at it first, and the next one when that one is out of calls (or refuses, or has nothing for the ticker): ticker
                lookups FMP first, latest prices EODHD first, weekly and monthly histories Alpha Vantage first (the only one with the whole
                history), daily closes EODHD first. Histories from two providers are joined where they meet.
              </span>
            </Panel>
            <For each={s().providers}>
              {(p) => <ProviderPanel p={p} onChange={changed} onLimits={(day, min) => save({ provider: p.id, day, min })} />}
            </For>
            <Panel title="Appearance">
              <div class={row}>
                <label class={field}>
                  <span>Accent colour</span>
                  <Select value={themePref.theme()} onChange={(v) => themePref.setTheme(v as never)} items={THEMES.map((t) => ({ value: t.id, label: t.label }))} />
                </label>
                <span class={spacer} />
                <span class={mutedSmall}>Light or dark follows the system.</span>
              </div>
            </Panel>
            <Panel title="Data">
              <div class={mutedSmall}>Holdings, settings and (later) the price cache and logs are kept in <span class={mono}>{s().data_dir}</span>.</div>
            </Panel>
          </>
        )}
      </Show>
    </div>
  );
}
