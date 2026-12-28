import {
  Button,
  Card,
  Dialog,
  EmptyState,
  Field,
  Hint,
  IconButton,
  ICONS,
  Nyu,
  Segmented,
  Select,
  SettingRow,
  Tag,
  TextInput,
  Toggle,
} from '@uwusuite/design';
import { useCallback, useEffect, useRef, useState } from 'react';
import {
  api,
  errorText,
  type ApiToken,
  type Integration,
  type IntegrationKind,
  type Passkey,
} from './api';
import { WALLPAPERS, wallpaperStyle } from './appearance';
import type { Appearance } from './board';
import { ago } from './format';
import * as passkey from './passkey';
import { toasts } from './toasts';

type Page = 'look' | 'integrations' | 'security' | 'import';

const PAGES: { id: Page; label: string; icon: typeof ICONS.settings }[] = [
  { id: 'look', label: 'Darstellung', icon: ICONS.appearance },
  { id: 'integrations', label: 'Integrationen', icon: ICONS.server },
  { id: 'security', label: 'Sicherheit', icon: ICONS.locked },
  { id: 'import', label: 'Import', icon: ICONS.import },
];

export function Settings({
  open,
  onClose,
  appearance,
  onAppearance,
  integrations,
  onIntegrationsChanged,
  onImported,
  onSignOut,
}: {
  open: boolean;
  onClose: () => void;
  appearance: Appearance;
  onAppearance: (change: Partial<Appearance>) => void;
  integrations: Integration[];
  onIntegrationsChanged: () => void;
  onImported: () => void;
  onSignOut: () => void;
}) {
  const [page, setPage] = useState<Page>('look');
  return (
    <Dialog open={open} onClose={onClose} width="lg" title="Einstellungen">
      <div className="flex min-h-[460px] gap-6 phone:flex-col phone:gap-3">
        <nav
          aria-label="Bereiche"
          className="flex w-44 shrink-0 flex-col gap-0.5 phone:w-full phone:flex-row phone:overflow-x-auto"
        >
          {PAGES.map((it) => (
            <button
              key={it.id}
              type="button"
              aria-current={page === it.id ? 'page' : undefined}
              onClick={() => setPage(it.id)}
              className={`flex items-center gap-2 rounded-control px-3 py-2 text-left text-body whitespace-nowrap ${page === it.id ? 'bg-pink-tint font-semibold text-pink-ink' : 'text-muted hover:text-ink'}`}
            >
              <it.icon size={18} aria-hidden />
              {it.label}
            </button>
          ))}
          <div className="flex-1" />
          <button
            type="button"
            onClick={onSignOut}
            className="flex items-center gap-2 rounded-control px-3 py-2 text-left text-body whitespace-nowrap text-muted hover:text-ink"
          >
            <ICONS.signOut size={18} aria-hidden />
            Abmelden
          </button>
        </nav>
        <div className="min-w-0 flex-1">
          {page === 'look' && <LookPage appearance={appearance} onChange={onAppearance} />}
          {page === 'integrations' && (
            <IntegrationsPage integrations={integrations} onChanged={onIntegrationsChanged} />
          )}
          {page === 'security' && <SecurityPage />}
          {page === 'import' && <ImportPage onImported={onImported} />}
        </div>
      </div>
    </Dialog>
  );
}

// ── Darstellung ──

function LookPage({
  appearance,
  onChange,
}: {
  appearance: Appearance;
  onChange: (change: Partial<Appearance>) => void;
}) {
  const file = useRef<HTMLInputElement>(null);
  const [uploading, setUploading] = useState(false);
  const look = appearance.look ?? 'uwu';
  const custom = appearance.wallpaper && !WALLPAPERS.some((it) => it.id === appearance.wallpaper);

  const upload = async (picked: File | undefined) => {
    if (!picked) return;
    setUploading(true);
    try {
      const form = new FormData();
      form.append('file', picked);
      const { url } = await api.post<{ url: string }>('/api/media', form);
      onChange({ wallpaper: url, look: 'glass' });
    } catch (error) {
      toasts.show(errorText(error), { tone: 'error' });
    } finally {
      setUploading(false);
    }
  };

  return (
    <div className="flex flex-col gap-4">
      <Card title="Aussehen">
        <SettingRow
          label="Stil"
          description="UwU: ruhig und klar. Glas: durchscheinende Kacheln über einem Hintergrundbild."
        >
          <Segmented
            label="Stil"
            value={look}
            onChange={(value) => onChange({ look: value })}
            options={[
              { value: 'uwu', label: 'UwU' },
              { value: 'glass', label: 'Glas' },
            ]}
          />
        </SettingRow>
        <SettingRow label="Farbschema">
          <Segmented
            label="Farbschema"
            value={appearance.theme ?? 'system'}
            onChange={(theme) => onChange({ theme })}
            options={[
              { value: 'system', label: 'System' },
              { value: 'light', label: 'Hell' },
              { value: 'dark', label: 'Dunkel' },
            ]}
          />
        </SettingRow>
        <SettingRow label="Kontrast">
          <Segmented
            label="Kontrast"
            value={appearance.contrast ?? 'system'}
            onChange={(contrast) => onChange({ contrast })}
            options={[
              { value: 'system', label: 'System' },
              { value: 'normal', label: 'Normal' },
              { value: 'high', label: 'Hoch' },
            ]}
          />
        </SettingRow>
        <SettingRow label="Bewegung">
          <Segmented
            label="Bewegung"
            value={appearance.motion ?? 'system'}
            onChange={(motion) => onChange({ motion })}
            options={[
              { value: 'system', label: 'System' },
              { value: 'on', label: 'An' },
              { value: 'off', label: 'Aus' },
            ]}
          />
        </SettingRow>
      </Card>
      <Card
        title="Hintergrund"
        subtitle={look === 'glass' ? undefined : 'Zu sehen im Stil „Glas“.'}
      >
        <div className="grid grid-cols-5 gap-2 phone:grid-cols-3">
          {WALLPAPERS.map((it) => {
            const style = wallpaperStyle(it.id);
            const chosen = (appearance.wallpaper ?? 'dawn') === it.id;
            return (
              <button
                key={it.id}
                type="button"
                aria-pressed={chosen}
                onClick={() => onChange({ wallpaper: it.id, look: 'glass' })}
                className={`flex flex-col gap-1 rounded-control p-1 text-caption ${chosen ? 'outline-2 outline-pink' : ''}`}
              >
                <span className={`block aspect-video rounded-[8px] bg-cover ${style.className}`} />
                {it.label}
              </button>
            );
          })}
          <button
            type="button"
            aria-pressed={!!custom}
            onClick={() => file.current?.click()}
            disabled={uploading}
            className={`flex flex-col gap-1 rounded-control p-1 text-caption ${custom ? 'outline-2 outline-pink' : ''}`}
          >
            <span
              className="grid aspect-video place-items-center rounded-[8px] border border-dashed border-hairline bg-cover bg-center"
              style={custom ? wallpaperStyle(appearance.wallpaper).style : undefined}
            >
              {!custom && <ICONS.upload size={18} aria-hidden />}
            </span>
            {uploading ? 'Lädt …' : 'Eigenes Bild'}
          </button>
          <input
            ref={file}
            type="file"
            accept="image/*"
            hidden
            onChange={(event) => void upload(event.target.files?.[0])}
          />
        </div>
      </Card>
    </div>
  );
}

// ── Integrationen ──

const INTEGRATION_KINDS: Record<
  IntegrationKind,
  { label: string; url: string; token?: string; help: string }
> = {
  proxmox: {
    label: 'Proxmox VE',
    url: 'https://pve.example.com:8006',
    token: 'root@pam!uwudash=00000000-0000-0000-0000-000000000000',
    help: 'Datacenter → Permissions → API Tokens → Add: Benutzer root@pam, Token-ID „uwudash“, „Privilege Separation“ an. Dann unter Permissions → Add → API Token Permission: Pfad /, Token wählen, Rolle PVEAuditor. Eintragen als benutzer@realm!tokenid=secret.',
  },
  immich: {
    label: 'Immich',
    url: 'https://photos.example.com',
    token: 'API-Schlüssel',
    help: 'Kontoeinstellungen → API-Schlüssel → Neuer API-Schlüssel, Berechtigung server.statistics. Der Schlüssel muss einem Admin gehören.',
  },
  kuma: {
    label: 'Uptime Kuma',
    url: 'https://status.example.com',
    token: 'uk1_…',
    help: 'Einstellungen → API-Schlüssel → API-Schlüssel hinzufügen, ohne Ablaufdatum. UwUDash liest damit /metrics.',
  },
  docker: {
    label: 'Docker',
    url: 'http://docker-socket-proxy:2375',
    help: 'Die Adresse eines Docker-Socket-Proxys (nur lesend, CONTAINERS=1, INFO=1). Kein Token nötig – den Socket nie direkt freigeben.',
  },
  loki: {
    label: 'Loki',
    url: 'http://loki.example.com:3100',
    help: 'Die Adresse von Loki selbst, nicht die von Grafana. Kein Token: UwUDash fragt nur /loki/api/v1/query_range.',
  },
  prometheus: {
    label: 'Prometheus',
    url: 'http://prometheus.example.com:9090',
    help: 'Die Adresse von Prometheus selbst. Gelesen werden die Werte von node_exporter, Job „node“ (im Widget änderbar).',
  },
};

interface IntegrationForm {
  id?: string;
  kind: IntegrationKind;
  name: string;
  url: string;
  secret: string;
  insecure_tls: boolean;
  has_secret: boolean;
}

function IntegrationsPage({
  integrations,
  onChanged,
}: {
  integrations: Integration[];
  onChanged: () => void;
}) {
  const [form, setForm] = useState<IntegrationForm | null>(null);
  const [busy, setBusy] = useState(false);
  const [testing, setTesting] = useState<string | null>(null);

  const save = async () => {
    if (!form) return;
    setBusy(true);
    try {
      const body: Record<string, unknown> = {
        kind: form.kind,
        name: form.name,
        url: form.url,
        insecure_tls: form.insecure_tls,
      };
      // Left out, the server keeps the token it has.
      if (!form.id || form.secret) body.secret = form.secret;
      const saved = form.id
        ? await api.put<Integration>(`/api/integrations/${form.id}`, body)
        : await api.post<Integration>('/api/integrations', body);
      setForm(null);
      onChanged();
      void test(saved);
    } catch (error) {
      toasts.show(errorText(error), { tone: 'error' });
    } finally {
      setBusy(false);
    }
  };

  const test = async (it: Integration) => {
    setTesting(it.id);
    try {
      const answer = await api.post<{ ok: boolean; error?: string }>(
        `/api/integrations/${it.id}/test`,
      );
      toasts.show(answer.ok ? `${it.name}: Verbindung klappt` : `${it.name}: ${answer.error}`, {
        tone: answer.ok ? 'success' : 'error',
      });
    } catch (error) {
      toasts.show(errorText(error), { tone: 'error' });
    } finally {
      setTesting(null);
    }
  };

  const remove = async (it: Integration) => {
    try {
      await api.delete(`/api/integrations/${it.id}`);
      onChanged();
    } catch (error) {
      toasts.show(errorText(error), { tone: 'error' });
    }
  };

  if (form) {
    const kind = INTEGRATION_KINDS[form.kind];
    return (
      <form
        className="flex flex-col gap-4"
        onSubmit={(event) => {
          event.preventDefault();
          void save();
        }}
      >
        <Field label="Art">
          {(id) => (
            <Select
              id={id}
              value={form.kind}
              disabled={!!form.id}
              onChange={(event) =>
                setForm({ ...form, kind: event.target.value as IntegrationKind })
              }
            >
              {Object.entries(INTEGRATION_KINDS).map(([value, it]) => (
                <option key={value} value={value}>
                  {it.label}
                </option>
              ))}
            </Select>
          )}
        </Field>
        <Hint>{kind.help}</Hint>
        <Field label="Name">
          {(id) => (
            <TextInput
              id={id}
              value={form.name}
              placeholder={kind.label}
              onChange={(event) => setForm({ ...form, name: event.target.value })}
            />
          )}
        </Field>
        <Field label="Adresse">
          {(id) => (
            <TextInput
              id={id}
              type="url"
              value={form.url}
              placeholder={kind.url}
              onChange={(event) => setForm({ ...form, url: event.target.value })}
            />
          )}
        </Field>
        {kind.token && (
          <Field
            label="Token"
            hint={
              form.has_secret
                ? 'Gespeichert und verschlüsselt. Leer lassen, um es zu behalten.'
                : 'Wird verschlüsselt gespeichert und nie wieder angezeigt.'
            }
          >
            {(id, describedBy) => (
              <TextInput
                id={id}
                aria-describedby={describedBy}
                type="password"
                autoComplete="off"
                value={form.secret}
                placeholder={form.has_secret ? '••••••••' : kind.token}
                onChange={(event) => setForm({ ...form, secret: event.target.value })}
              />
            )}
          </Field>
        )}
        <Toggle
          label="Eigenes Zertifikat erlauben"
          description="Für selbst signierte Zertifikate, wie Proxmox sie mitbringt."
          checked={form.insecure_tls}
          onChange={(insecure_tls) => setForm({ ...form, insecure_tls })}
        />
        <div className="flex justify-end gap-2">
          <Button type="button" variant="ghost" onClick={() => setForm(null)}>
            Abbrechen
          </Button>
          <Button type="submit" busy={busy} disabled={!form.name.trim() || !form.url.trim()}>
            Speichern
          </Button>
        </div>
      </form>
    );
  }

  const add = () =>
    setForm({
      kind: 'proxmox',
      name: '',
      url: '',
      secret: '',
      insecure_tls: false,
      has_secret: false,
    });

  return (
    <div className="flex flex-col gap-3">
      {integrations.length === 0 ? (
        <EmptyState
          compact
          art={<Nyu shell="box" mood="puzzled" size={72} title="" />}
          title="Noch keine Integrationen"
          body="Proxmox, Immich, Uptime Kuma und Docker brauchen eine, damit ihre Widgets etwas zeigen."
          action={
            <Button icon={ICONS.add} onClick={add}>
              Integration hinzufügen
            </Button>
          }
        />
      ) : (
        <>
          <ul className="flex flex-col divide-y divide-hairline rounded-[var(--uwu-radius-card)] border border-hairline bg-surface">
            {integrations.map((it) => (
              <li key={it.id} className="flex items-center gap-3 px-4 py-3">
                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-2">
                    <span className="truncate text-body font-semibold">{it.name}</span>
                    <Tag>{INTEGRATION_KINDS[it.kind]?.label ?? it.kind}</Tag>
                    {INTEGRATION_KINDS[it.kind]?.token && !it.has_secret && (
                      <Tag tone="warning">Kein Token</Tag>
                    )}
                  </div>
                  <div className="truncate text-meta text-muted">{it.url}</div>
                </div>
                <Button
                  size="sm"
                  variant="secondary"
                  busy={testing === it.id}
                  onClick={() => void test(it)}
                >
                  Testen
                </Button>
                <IconButton
                  size="sm"
                  icon={ICONS.edit}
                  label="Bearbeiten"
                  onClick={() => setForm({ ...it, id: it.id, secret: '' })}
                />
                <IconButton
                  size="sm"
                  icon={ICONS.delete}
                  label="Entfernen"
                  onClick={() => void remove(it)}
                />
              </li>
            ))}
          </ul>
          <div>
            <Button variant="secondary" icon={ICONS.add} onClick={add}>
              Integration hinzufügen
            </Button>
          </div>
        </>
      )}
    </div>
  );
}

// ── Sicherheit ──

function SecurityPage() {
  const [passkeys, setPasskeys] = useState<Passkey[] | null>(null);
  const [adding, setAdding] = useState(false);
  const [current, setCurrent] = useState('');
  const [next, setNext] = useState('');
  const [changing, setChanging] = useState(false);

  const load = useCallback(() => {
    api
      .get<Passkey[]>('/api/auth/passkeys')
      .then(setPasskeys)
      .catch(() => setPasskeys([]));
  }, []);
  useEffect(load, [load]);

  const addPasskey = async () => {
    setAdding(true);
    try {
      const { key, options } = await api.post<{ key: string; options: Record<string, unknown> }>(
        '/api/auth/passkeys/options',
      );
      const credential = await passkey.create(options);
      const name = navigator.userAgent.includes('Mac')
        ? 'Mac'
        : navigator.userAgent.includes('iPhone')
          ? 'iPhone'
          : 'Passkey';
      await api.post('/api/auth/passkeys', { key, name, credential });
      toasts.show('Passkey hinzugefügt', { tone: 'success' });
      load();
    } catch (error) {
      if (!(error instanceof DOMException && error.name === 'NotAllowedError')) {
        toasts.show(errorText(error), { tone: 'error' });
      }
    } finally {
      setAdding(false);
    }
  };

  const removePasskey = async (it: Passkey) => {
    try {
      await api.delete(`/api/auth/passkeys/${it.id}`);
      load();
    } catch (error) {
      toasts.show(errorText(error), { tone: 'error' });
    }
  };

  const changePassword = async () => {
    setChanging(true);
    try {
      await api.post('/api/auth/password', { current, new: next });
      setCurrent('');
      setNext('');
      toasts.show(
        'Passwort geändert, alle anderen Geräte sind abgemeldet. API-Tokens gelten weiter.',
        {
          tone: 'success',
        },
      );
    } catch (error) {
      toasts.show(errorText(error), { tone: 'error' });
    } finally {
      setChanging(false);
    }
  };

  return (
    <div className="flex flex-col gap-4">
      <Card
        title="Passkeys"
        subtitle="Anmelden mit Touch ID, Face ID oder einem Sicherheitsschlüssel."
        aside={
          passkey.supported() && (
            <Button size="sm" icon={ICONS.passkey} busy={adding} onClick={() => void addPasskey()}>
              Hinzufügen
            </Button>
          )
        }
      >
        {passkeys === null ? null : passkeys.length === 0 ? (
          <p className="text-meta text-muted">
            Noch keiner. Das Passwort bleibt immer als Rückfall.
          </p>
        ) : (
          <ul className="flex flex-col divide-y divide-hairline">
            {passkeys.map((it) => (
              <li key={it.id} className="flex items-center gap-3 py-2">
                <ICONS.passkey size={18} aria-hidden className="text-muted" />
                <div className="min-w-0 flex-1">
                  <div className="truncate text-body">{it.name}</div>
                  <div className="text-meta text-muted">
                    Hinzugefügt {ago(it.created)}
                    {it.used ? ` · zuletzt ${ago(it.used)}` : ''}
                  </div>
                </div>
                <IconButton
                  size="sm"
                  icon={ICONS.delete}
                  label="Entfernen"
                  onClick={() => void removePasskey(it)}
                />
              </li>
            ))}
          </ul>
        )}
      </Card>
      <ApiTokens />
      <Card title="Passwort ändern">
        <form
          className="flex flex-col gap-3"
          onSubmit={(event) => {
            event.preventDefault();
            void changePassword();
          }}
        >
          <Field label="Aktuelles Passwort">
            {(id) => (
              <TextInput
                id={id}
                type="password"
                autoComplete="current-password"
                value={current}
                onChange={(event) => setCurrent(event.target.value)}
              />
            )}
          </Field>
          <Field label="Neues Passwort" hint="Mindestens 8 Zeichen.">
            {(id, describedBy) => (
              <TextInput
                id={id}
                aria-describedby={describedBy}
                type="password"
                autoComplete="new-password"
                value={next}
                onChange={(event) => setNext(event.target.value)}
              />
            )}
          </Field>
          <div>
            <Button type="submit" busy={changing} disabled={!current || next.length < 8}>
              Ändern
            </Button>
          </div>
        </form>
      </Card>
    </div>
  );
}

/** Read-only tokens for other programs: they see which services are up, nothing else. */
function ApiTokens() {
  const [tokens, setTokens] = useState<ApiToken[] | null>(null);
  const [name, setName] = useState('');
  const [busy, setBusy] = useState(false);
  const [made, setMade] = useState<string | null>(null);

  const load = useCallback(() => {
    api
      .get<ApiToken[]>('/api/auth/tokens')
      .then(setTokens)
      .catch(() => setTokens([]));
  }, []);
  useEffect(load, [load]);

  const add = async () => {
    setBusy(true);
    try {
      const answer = await api.post<{ token: string }>('/api/auth/tokens', { name });
      setName('');
      setMade(answer.token);
      load();
    } catch (error) {
      toasts.show(errorText(error), { tone: 'error' });
    } finally {
      setBusy(false);
    }
  };

  const revoke = async (it: ApiToken) => {
    if (!window.confirm(`Token „${it.name}“ widerrufen? Programme damit verlieren den Zugriff.`))
      return;
    try {
      await api.delete(`/api/auth/tokens/${encodeURIComponent(it.id)}`);
      load();
    } catch (error) {
      toasts.show(errorText(error), { tone: 'error' });
    }
  };

  const copy = async () => {
    if (!made) return;
    try {
      await navigator.clipboard.writeText(made);
      toasts.show('Token kopiert', { tone: 'success' });
    } catch (error) {
      toasts.show(errorText(error), { tone: 'error' });
    }
  };

  return (
    <Card
      title="API-Tokens"
      subtitle="Nur zum Lesen, welche Dienste laufen (GET /api/services mit Authorization: Bearer …). Gelten auch nach einem Passwortwechsel, bis sie widerrufen werden."
    >
      <div className="flex flex-col gap-3">
        {tokens === null ? null : tokens.length === 0 ? (
          <p className="text-meta text-muted">Noch keiner.</p>
        ) : (
          <ul className="flex flex-col divide-y divide-hairline">
            {tokens.map((it) => (
              <li key={it.id} className="flex items-center gap-3 py-2">
                <ICONS.locked size={18} aria-hidden className="text-muted" />
                <div className="min-w-0 flex-1">
                  <div className="truncate text-body">{it.name}</div>
                  <div className="text-meta text-muted">
                    Erstellt {ago(it.created)}
                    {it.used ? ` · zuletzt benutzt ${ago(it.used)}` : ' · noch nie benutzt'}
                  </div>
                </div>
                <IconButton
                  size="sm"
                  icon={ICONS.delete}
                  label="Widerrufen"
                  onClick={() => void revoke(it)}
                />
              </li>
            ))}
          </ul>
        )}
        <form
          className="flex items-end gap-2"
          onSubmit={(event) => {
            event.preventDefault();
            void add();
          }}
        >
          <div className="min-w-0 flex-1">
            <Field label="Name">
              {(id) => (
                <TextInput
                  id={id}
                  placeholder="z. B. Mello"
                  maxLength={80}
                  value={name}
                  onChange={(event) => setName(event.target.value)}
                />
              )}
            </Field>
          </div>
          <Button type="submit" icon={ICONS.add} busy={busy}>
            Erstellen
          </Button>
        </form>
      </div>
      {made && (
        <div className="mt-3 flex flex-col gap-2 rounded-lg border border-hairline p-3">
          <p className="text-meta">
            Jetzt kopieren: der Token wird nur dieses eine Mal angezeigt, gespeichert ist nur sein
            Hash.
          </p>
          <div className="flex items-center gap-2">
            <TextInput
              readOnly
              aria-label="Neuer API-Token"
              className="min-w-0 flex-1 font-mono"
              value={made}
              onFocus={(event) => event.target.select()}
            />
            <IconButton icon={ICONS.copy} label="Kopieren" onClick={() => void copy()} />
            <Button size="sm" onClick={() => setMade(null)}>
              Fertig
            </Button>
          </div>
        </div>
      )}
    </Card>
  );
}

// ── Import ──

function ImportPage({ onImported }: { onImported: () => void }) {
  const [configured, setConfigured] = useState(false);
  const [busy, setBusy] = useState(false);
  const [summary, setSummary] = useState<string | null>(null);
  const file = useRef<HTMLInputElement>(null);

  useEffect(() => {
    api
      .get<{ homarr_configured: boolean }>('/api/import')
      .then((it) => setConfigured(it.homarr_configured))
      .catch(() => {});
  }, []);

  const run = async (picked?: File) => {
    setBusy(true);
    try {
      let answer: { summary: string };
      if (picked) {
        const form = new FormData();
        form.append('db', picked);
        answer = await api.post('/api/import/homarr', form);
      } else {
        answer = await api.post('/api/import/homarr/configured');
      }
      setSummary(answer.summary);
      onImported();
    } catch (error) {
      toasts.show(errorText(error), { tone: 'error' });
    } finally {
      setBusy(false);
    }
  };

  return (
    <Card
      title="Aus Homarr übernehmen"
      subtitle="Apps, Gruppen, Widgets und Bilder. Das jetzige Board wird ersetzt."
    >
      <div className="flex flex-col gap-3">
        <Hint tone="warning">
          Alles, was jetzt auf dem Board ist, wird überschrieben. Integrationen bleiben.
        </Hint>
        <div className="flex flex-wrap gap-2">
          {configured && (
            <Button icon={ICONS.import} busy={busy} onClick={() => void run()}>
              Aus der eingebundenen Datenbank
            </Button>
          )}
          <Button
            variant={configured ? 'secondary' : 'primary'}
            icon={ICONS.upload}
            disabled={busy}
            onClick={() => file.current?.click()}
          >
            db.sqlite hochladen
          </Button>
          <input
            ref={file}
            type="file"
            accept=".sqlite,.db,application/vnd.sqlite3,application/x-sqlite3"
            hidden
            onChange={(event) => {
              const picked = event.target.files?.[0];
              event.target.value = '';
              if (picked) void run(picked);
            }}
          />
        </div>
        {summary && <Hint tone="success">{summary}</Hint>}
        <p className="text-meta text-muted">
          Homarrs Datenbank liegt unter <code>appdata/db/db.sqlite</code>. Integrationen und ihre
          Tokens werden nicht übernommen – leg sie unter „Integrationen“ neu an und wähle sie in den
          Widgets aus.
        </p>
      </div>
    </Card>
  );
}
