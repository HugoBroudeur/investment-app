import { For, Show, createResource, createSignal, onCleanup, onMount } from "solid-js";
import { createStore } from "solid-js/store";
import { css } from "styled-system/css";
import { api, errText, type AlertRule, type EmailPreset, type NotificationSettings } from "./api";
import { Badge, Button, Checkbox, Input, Note, NumberField, Panel, Select } from "./ui";
import { field, mono, muted, mutedSmall, row, spacer, table } from "./ui/styles";

const ui = {
  page: css({ display: "grid", gridTemplateColumns: "minmax(0, 1fr) minmax(0, 1fr)", gap: "3", alignItems: "start", "@media (max-width: 1000px)": { gridTemplateColumns: "1fr" } }),
  col: css({ display: "flex", flexDirection: "column", gap: "3", minW: "0" }),
  grid: css({ display: "grid", gridTemplateColumns: "minmax(0, 1fr) minmax(0, 1fr)", gap: "2" }),
  body: css({ whiteSpace: "pre-wrap", fontSize: "xs", m: "0", mt: "1", color: "fg.muted", fontFamily: "mono" }),
  event: css({ borderTopWidth: "1px", borderColor: "border", pt: "1.5", "&:first-child": { borderTopWidth: "0", pt: "0" } }),
};

const KINDS = [
  { value: "price_below", label: "Price at or below" },
  { value: "price_above", label: "Price at or above" },
  { value: "rebalance", label: "Time to rebalance" },
  { value: "dip", label: "Dip in a stable instrument" },
];
const HOURS = [{ value: "", label: "none" }, ...Array.from({ length: 24 }, (_, h) => ({ value: String(h), label: `${String(h).padStart(2, "0")}:00` }))];
const when = (ms: number) => new Date(ms).toLocaleString("en-GB", { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });

/** Notifications tab: where emails go, when checks run, the alert rules and what was sent. */
export default function NotificationsView() {
  const [settings, { mutate }] = createResource(() => api.getNotifications());
  const [rules, { refetch: refetchRules }] = createResource(() => api.listAlertRules().catch(() => [] as AlertRule[]));
  const [events, { refetch: refetchEvents }] = createResource(() => api.recentAlerts().catch(() => []));
  const [next, { refetch: refetchNext }] = createResource(() => api.nextAlertCheck().catch(() => null));
  const [msg, setMsg] = createSignal<{ tone?: "warn" | "danger"; text: string } | null>(null);

  onMount(() => {
    const un = api.onAlerts((r) => {
      setMsg(r.Err ? { tone: "danger", text: r.Err } : { text: `Scheduled check: ${r.Ok?.message}` });
      void refetchEvents(); void refetchRules(); void refetchNext();
    }).catch(() => undefined);
    onCleanup(() => void un.then((u) => u?.()));
  });

  const run = async (f: () => Promise<string | void>) => {
    setMsg(null);
    try { const m = await f(); if (m) setMsg({ text: m }); } catch (e) { setMsg({ tone: "danger", text: errText(e) }); }
  };
  const checkNow = () => run(async () => {
    const r = await api.checkAlertsNow();
    await Promise.all([refetchEvents(), refetchRules()]);
    return r.message;
  });

  return (
    <div class={ui.page}>
      <div class={ui.col}>
        <Show when={settings()} fallback={<Show when={settings.error}><Note tone="danger">{errText(settings.error)}</Note></Show>}>
          {(s) => <EmailPanel initial={s()} onSaved={(n) => { mutate(n); void refetchNext(); }} onMessage={(text, tone) => setMsg({ text, tone })} />}
        </Show>
        <Show when={msg()}>{(m) => <Note tone={m().tone}>{m().text}</Note>}</Show>
      </div>
      <div class={ui.col}>
        <RulesPanel rules={rules() ?? []} onChange={() => void refetchRules()} onError={(t) => setMsg({ tone: "danger", text: t })}
          extra={
            <div class={row}>
              <Show when={settings()?.enabled} fallback={<span class={mutedSmall}>scheduled checks off</span>}>
                <span class={mutedSmall}>{next() ? `next check ${when(next()!)}` : "first check in a minute"}</span>
              </Show>
              <Button size="sm" onClick={checkNow} title="Check the rules now with the prices the app has (quiet hours ignored); emails what fires">Check now</Button>
            </div>
          } />
        <Panel title="Recent alerts">
          <For each={events()} fallback={<span class={mutedSmall}>None yet. Every alert email (or failed attempt) appears here.</span>}>
            {(e) => (
              <div class={ui.event}>
                <div class={row}>
                  <strong class={css({ fontSize: "sm" })}>{e.subject}</strong>
                  <span class={spacer} />
                  <Show when={e.error} fallback={<Badge tone="okOutline">sent</Badge>}><Badge tone="dangerOutline" title={e.error!}>not sent</Badge></Show>
                  <span class={mutedSmall}>{when(e.at)}</span>
                </div>
                <Show when={e.error}><span class={css({ fontSize: "xs", color: "danger" })}>{e.error}</span></Show>
                <pre class={ui.body}>{e.body}</pre>
              </div>
            )}
          </For>
        </Panel>
      </div>
    </div>
  );
}

function EmailPanel(props: { initial: NotificationSettings; onSaved: (s: NotificationSettings) => void; onMessage: (t: string, tone?: "warn" | "danger") => void }) {
  const [s, setS] = createStore<NotificationSettings>(structuredClone(props.initial));
  const [password, setPassword] = createSignal("");
  const [busy, setBusy] = createSignal(false);
  const act = async (f: () => Promise<void>) => {
    setBusy(true);
    try { await f(); } catch (e) { props.onMessage(errText(e), "danger"); } finally { setBusy(false); }
  };
  const save = () => act(async () => { const n = await api.updateNotifications({ ...s }); setS(n); props.onSaved(n); props.onMessage("Saved."); });
  const savePassword = () => act(async () => { const n = await api.setSmtpPassword(password()); setPassword(""); setS("password_set", n.password_set); props.onSaved({ ...s, password_set: n.password_set }); props.onMessage("Password saved in the system keychain."); });
  const clearPassword = () => act(async () => { const n = await api.clearSmtpPassword(); setS("password_set", n.password_set); props.onSaved({ ...s, password_set: n.password_set }); });
  const test = () => act(async () => { await api.updateNotifications({ ...s, enabled: s.enabled && !!s.smtp_host }); props.onMessage(await api.sendTestEmail()); });
  const hour = (h: number | null) => (h == null ? "" : String(h));

  return (
    <>
      <QuickSetup current={s} onDone={(n, text, ok) => { setS(n); props.onSaved(n); props.onMessage(text, ok ? undefined : "danger"); }} />
      <Panel title="Email" extra={<div class={row}><Button size="sm" disabled={busy()} onClick={test} title="Saves, then sends a test email">Send test email</Button><Button size="sm" variant="solid" disabled={busy()} onClick={save}>Save</Button></div>}>
        <div class={ui.grid}>
          <label class={field}><span>SMTP server</span><Input value={s.smtp_host} placeholder="smtp.gmail.com" onInput={(e) => setS("smtp_host", e.currentTarget.value)} /></label>
          <div class={row}>
            <label class={field}><span>Security</span>
              <Select value={s.security} onChange={(v) => setS({ security: v as "starttls" | "tls", smtp_port: v === "tls" ? 465 : 587 })} items={[{ value: "starttls", label: "STARTTLS" }, { value: "tls", label: "TLS (SSL)" }]} />
            </label>
            <label class={field}><span>Port</span><NumberField value={s.smtp_port || null} optional min={1} max={65535} width="5rem" placeholder={s.security === "tls" ? "465" : "587"} onChange={(v) => setS("smtp_port", v ?? 0)} /></label>
          </div>
          <label class={field}><span>From</span><Input value={s.from} placeholder="me@example.org" onInput={(e) => setS("from", e.currentTarget.value)} /></label>
          <label class={field}><span>To</span><Input value={s.to} placeholder="me@example.org" onInput={(e) => setS("to", e.currentTarget.value)} /></label>
          <label class={field}><span>Username <span class={muted}>(empty: the From address)</span></span><Input value={s.username} autocomplete="off" onInput={(e) => setS("username", e.currentTarget.value)} /></label>
          <form class={field} onSubmit={(e) => { e.preventDefault(); void savePassword(); }}>
            <span>Password {s.password_set ? <Badge tone="okOutline">saved</Badge> : <Badge tone="warnOutline">not set</Badge>}</span>
            <div class={row}>
              <Input type="password" autocomplete="off" value={password()} placeholder={s.password_set ? "replace…" : "app password"} onInput={(e) => setPassword(e.currentTarget.value)} class={css({ flex: "1" })} />
              <Button type="submit" size="sm" disabled={busy() || !password()}>Save</Button>
              <Show when={s.password_set}><Button size="sm" variant="ghost" disabled={busy()} onClick={clearPassword}>Forget</Button></Show>
            </div>
          </form>
        </div>
        <span class={mutedSmall}>The password goes to the system keychain and is never shown again. Most providers need an app password: the quick setup above links to the page that makes one.</span>
      </Panel>
      <Panel title="Schedule" extra={<Button size="sm" variant="solid" disabled={busy()} onClick={save}>Save</Button>}>
        <Checkbox checked={s.enabled} onChange={(v) => setS("enabled", v)}>Check the rules while the app runs</Checkbox>
        <div class={row}>
          <label class={field}><span>Every (minutes)</span><NumberField value={s.every_minutes} min={5} max={1440} step={5} width="5rem" onChange={(v) => setS("every_minutes", v ?? 60)} /></label>
          <label class={field}><span>Quiet from</span><Select value={hour(s.quiet_from_hour)} onChange={(v) => setS("quiet_from_hour", v === "" ? null : Number(v))} items={HOURS} /></label>
          <label class={field}><span>to</span><Select value={hour(s.quiet_to_hour)} onChange={(v) => setS("quiet_to_hour", v === "" ? null : Number(v))} items={HOURS} /></label>
        </div>
        <Checkbox checked={s.refresh_prices} onChange={(v) => setS("refresh_prices", v)} title="Uses the API budget: one call per looked-up holding whose price is out of date">Refresh the portfolio's prices before each check (uses API calls)</Checkbox>
        <span class={mutedSmall}>Alerts found in quiet hours wait until they end. While checks are on, closing the window hides it to the tray and checks keep running; quit from the tray menu.</span>
      </Panel>
    </>
  );
}

/** Email from one address: the provider's server filled in, its app-password page opened in the
 *  default browser, the password pasted back, then a test email. */
function QuickSetup(props: { current: NotificationSettings; onDone: (s: NotificationSettings, text: string, ok: boolean) => void }) {
  const [presets] = createResource(() => api.emailPresets().catch(() => [] as EmailPreset[]));
  const configured = () => !!props.current.smtp_host && props.current.password_set;
  const [open, setOpen] = createSignal(!configured());
  const [address, setAddress] = createSignal(props.current.from);
  const [picked, setPicked] = createSignal<string | null>(null);
  const [password, setPassword] = createSignal("");
  const [busy, setBusy] = createSignal(false);
  const domain = () => address().trim().split("@")[1]?.toLowerCase() ?? "";
  const detected = () => presets()?.find((p) => p.domains.includes(domain()));
  const preset = () => presets()?.find((p) => p.id === (picked() ?? detected()?.id));
  const validAddress = () => /^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(address().trim());
  const usesSaved = () => props.current.password_set && preset()?.host === props.current.smtp_host;
  const go = async () => {
    const p = preset();
    if (!p) return;
    setBusy(true);
    try {
      const r = await api.emailQuickSetup(address().trim(), p.id, password());
      setPassword("");
      props.onDone(r.settings, r.message, r.sent);
      if (r.sent) setOpen(false);
    } catch (e) { props.onDone(props.current, errText(e), false); } finally { setBusy(false); }
  };
  const step = css({ display: "flex", flexDirection: "column", gap: "1.5" });
  const num = css({ fontSize: "xs", fontWeight: "semibold", color: "fg.muted", textTransform: "uppercase", letterSpacing: "0.04em" });

  return (
    <Panel title="Quick email setup" extra={<Button size="sm" variant="ghost" onClick={() => setOpen(!open())}>{open() ? "Hide" : configured() ? "Set up again" : "Show"}</Button>}>
      <Show when={open()} fallback={<span class={mutedSmall}>{configured() ? `Alerts go to ${props.current.to} through ${props.current.smtp_host}.` : "Not set up yet."}</span>}>
        <div class={step}>
          <span class={num}>1 · Your email address</span>
          <div class={row}>
            <Input value={address()} placeholder="me@gmail.com" autocomplete="email" onInput={(e) => { setAddress(e.currentTarget.value); setPicked(null); }} class={css({ flex: "1" })} />
            <Select value={preset()?.id ?? ""} onChange={(v) => setPicked(v || null)} items={[{ value: "", label: "provider…" }, ...(presets() ?? []).map((p) => ({ value: p.id, label: p.name }))]} />
          </div>
          <span class={mutedSmall}>Alerts are sent from this address to itself. You can change the recipient below afterwards.</span>
        </div>
        <Show when={validAddress() && !preset()}>
          <Note tone="warn">{domain()} isn't a provider the quick setup knows. Pick one above if it's hosted by one of them, or fill in the form below with your provider's SMTP server.</Note>
        </Show>
        <Show when={preset()}>
          {(p) => (
            <>
              <div class={step}>
                <span class={num}>2 · Make an app password</span>
                <ol class={css({ m: "0", pl: "5", listStyleType: "decimal", fontSize: "sm", display: "flex", flexDirection: "column", gap: "1" })}>
                  <For each={p().steps}>{(t) => <li>{t}</li>}</For>
                </ol>
                <div class={row}>
                  <Button size="sm" onClick={() => void api.openUrl(p().password_page)} title={p().password_page}>Open {p().name}'s app password page ↗</Button>
                  <span class={mutedSmall}>opens in your browser</span>
                </div>
                <Show when={p().note}><Note tone="warn">{p().note}</Note></Show>
              </div>
              <form class={step} onSubmit={(e) => { e.preventDefault(); void go(); }}>
                <span class={num}>3 · Paste it and send a test</span>
                <div class={row}>
                  <Input type="password" autocomplete="off" value={password()} placeholder={usesSaved() ? "saved: paste only to replace it" : "app password"} onInput={(e) => setPassword(e.currentTarget.value)} class={css({ flex: "1" })} />
                  <Button type="submit" size="sm" variant="solid" disabled={busy() || !validAddress() || (!password() && !usesSaved())}>{busy() ? "Sending…" : "Save and send test email"}</Button>
                </div>
                <span class={mutedSmall}>Uses {p().host}:{p().port}. The password goes to the system keychain only, never to a file.</span>
              </form>
            </>
          )}
        </Show>
      </Show>
    </Panel>
  );
}

const blank = (): AlertRule => ({ id: null, kind: "price_below", ticker: "", price_gbp: "", min_score: 60, enabled: true, cooldown_hours: 24, last_sent: null, description: "" });

function RulesPanel(props: { rules: AlertRule[]; onChange: () => void; onError: (t: string) => void; extra: any }) {
  const [draft, setDraft] = createStore<AlertRule>(blank());
  const [adding, setAdding] = createSignal(false);
  const save = async (r: AlertRule) => {
    try { await api.saveAlertRule(r); props.onChange(); return true; } catch (e) { props.onError(errText(e)); return false; }
  };
  const add = async () => { if (await save({ ...draft })) { setAdding(false); setDraft(blank()); } };
  const isPrice = () => draft.kind === "price_above" || draft.kind === "price_below";

  return (
    <Panel title="Alert rules" extra={props.extra}>
      <table class={table}>
        <thead><tr><th>On</th><th>When</th><th data-num>Quiet for</th><th>Last sent</th><th /></tr></thead>
        <tbody>
          <For each={props.rules} fallback={<tr><td colspan={5} class={mutedSmall}>No rules yet.</td></tr>}>
            {(r) => (
              <tr>
                <td><Checkbox checked={r.enabled} onChange={(v) => void save({ ...r, enabled: v })} title="On / off" /></td>
                <td>{r.description}</td>
                <td data-num>{r.cooldown_hours} h</td>
                <td class={mutedSmall}>{r.last_sent ? when(r.last_sent) : "—"}</td>
                <td><Button size="sm" variant="ghost" onClick={() => api.deleteAlertRule(r.id!).then(props.onChange, (e) => props.onError(errText(e)))} title="Delete">✕</Button></td>
              </tr>
            )}
          </For>
        </tbody>
      </table>
      <Show when={adding()} fallback={<div class={row}><Button size="sm" onClick={() => setAdding(true)}>Add a rule</Button></div>}>
        <div class={row}>
          <Select value={draft.kind} onChange={(v) => setDraft("kind", v as AlertRule["kind"])} items={KINDS} />
          <Show when={isPrice()}>
            <Input value={draft.ticker ?? ""} placeholder="ticker, e.g. VUSA" onInput={(e) => setDraft("ticker", e.currentTarget.value)} class={`${mono} ${css({ w: "8rem" })}`} aria-label="ticker" />
            <Input value={draft.price_gbp ?? ""} placeholder="£ price" onInput={(e) => setDraft("price_gbp", e.currentTarget.value)} class={css({ w: "6rem" })} aria-label="price in £" />
          </Show>
          <Show when={draft.kind === "dip"}>
            <label class={row}><span class={mutedSmall}>score ≥</span><NumberField value={draft.min_score} min={0} max={100} step={5} width="4rem" onChange={(v) => setDraft("min_score", v ?? 60)} /></label>
          </Show>
          <label class={row}><span class={mutedSmall}>not again for</span><NumberField value={draft.cooldown_hours} min={0} max={2160} width="4rem" onChange={(v) => setDraft("cooldown_hours", v ?? 24)} /><span class={mutedSmall}>h</span></label>
          <span class={spacer} />
          <Button size="sm" variant="ghost" onClick={() => setAdding(false)}>Cancel</Button>
          <Button size="sm" variant="solid" onClick={add}>Add</Button>
        </div>
        <span class={mutedSmall}>
          {isPrice() ? "Uses the holding's latest price in £ (refreshed or entered). The ticker must be one of your holdings."
            : draft.kind === "rebalance" ? "Fires when an asset class is outside the band of the strategy you follow; the email lists what to buy and sell."
            : "Fires when the opportunity scan flags a dip with at least this score; the email says why."}
        </span>
      </Show>
      <span class={mutedSmall}>Emails say why, with the data. The app never places orders: you decide and trade on Scottish Widows.</span>
    </Panel>
  );
}
