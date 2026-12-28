import {
  Button,
  Dialog,
  Field,
  Hint,
  ICONS,
  Select,
  TextArea,
  TextInput,
  Toggle,
} from '@uwusuite/design';
import { useRef, useState } from 'react';
import { api, errorText, type Integration, type IntegrationKind } from './api';
import { KINDS, type Item } from './board';
import { AppIcon } from './Tile';
import { toasts } from './toasts';

/** The dashboard-icons picture for a name: "Uptime Kuma" → uptime-kuma.svg. */
export function dashboardIcon(name: string): string {
  const slug = name
    .toLowerCase()
    .normalize('NFKD')
    .replace(/[̀-ͯ]/g, '')
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-|-$/g, '');
  return slug ? `https://cdn.jsdelivr.net/gh/homarr-labs/dashboard-icons/svg/${slug}.svg` : '';
}

const SIZES = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];

export function ItemEditor({
  item: initial,
  isNew,
  integrations,
  onSave,
  onClose,
}: {
  item: Item;
  isNew: boolean;
  integrations: Integration[];
  onSave: (item: Item) => void;
  onClose: () => void;
}) {
  const [item, setItem] = useState(initial);
  const [uploading, setUploading] = useState(false);
  const file = useRef<HTMLInputElement>(null);
  const set = (change: Partial<Item>) => setItem((it) => ({ ...it, ...change }));
  const option = (key: string, value: unknown) =>
    setItem((it) => ({ ...it, options: { ...it.options, [key]: value } }));
  const text = (key: string) => String(item.options[key] ?? '');
  const flag = (key: string) => item.options[key] === true;

  const needsIntegration = (
    ['immich', 'kuma', 'docker', 'proxmox', 'loki', 'prometheus'] as const
  ).includes(item.kind as IntegrationKind);
  const choices = integrations.filter((it) => it.kind === item.kind);
  const urlError =
    item.url && !/^https?:\/\//i.test(item.url) ? 'Mit http:// oder https:// beginnen' : undefined;
  const valid = item.kind === 'app' ? !!item.name.trim() && !!item.url && !urlError : true;

  const upload = async (picked: File | undefined) => {
    if (!picked) return;
    setUploading(true);
    try {
      const form = new FormData();
      form.append('file', picked);
      const { url } = await api.post<{ url: string }>('/api/media', form);
      set({ icon: url });
    } catch (error) {
      toasts.show(errorText(error), { tone: 'error' });
    } finally {
      setUploading(false);
    }
  };

  return (
    <Dialog
      open
      onClose={onClose}
      width="md"
      title={`${KINDS[item.kind].label} ${isNew ? 'hinzufügen' : 'bearbeiten'}`}
      closeOnOutsideClick={false}
      footer={
        <>
          <Button variant="ghost" onClick={onClose}>
            Abbrechen
          </Button>
          <Button
            disabled={!valid}
            onClick={() => onSave({ ...item, name: item.name.trim(), url: item.url.trim() })}
          >
            {isNew ? 'Hinzufügen' : 'Übernehmen'}
          </Button>
        </>
      }
    >
      <form
        className="flex flex-col gap-4"
        onSubmit={(event) => {
          event.preventDefault();
          if (valid) onSave(item);
        }}
      >
        <Field label="Name">
          {(id, describedBy) => (
            <TextInput
              id={id}
              aria-describedby={describedBy}
              value={item.name}
              autoFocus
              placeholder={KINDS[item.kind].label}
              onChange={(event) => set({ name: event.target.value })}
            />
          )}
        </Field>

        {item.kind === 'app' && (
          <>
            <Field label="Adresse" error={urlError}>
              {(id, describedBy) => (
                <TextInput
                  id={id}
                  aria-describedby={describedBy}
                  aria-invalid={!!urlError}
                  value={item.url}
                  type="url"
                  inputMode="url"
                  placeholder="https://app.example.com"
                  onChange={(event) => set({ url: event.target.value })}
                />
              )}
            </Field>
            <Field label="Beschreibung">
              {(id, describedBy) => (
                <TextInput
                  id={id}
                  aria-describedby={describedBy}
                  value={item.description}
                  onChange={(event) => set({ description: event.target.value })}
                />
              )}
            </Field>
            <Field
              label="Bild"
              hint="Eine Adresse, ein eigenes Bild oder eins aus dashboard-icons."
            >
              {(id, describedBy) => (
                <div className="flex items-center gap-2">
                  <AppIcon item={item} size={40} />
                  <TextInput
                    id={id}
                    aria-describedby={describedBy}
                    value={item.icon}
                    placeholder="https://…"
                    onChange={(event) => set({ icon: event.target.value })}
                  />
                  <Button
                    type="button"
                    variant="secondary"
                    icon={ICONS.image}
                    disabled={!item.name.trim()}
                    title="Aus dashboard-icons, nach dem Namen"
                    onClick={() => set({ icon: dashboardIcon(item.name) })}
                  >
                    Suchen
                  </Button>
                  <Button
                    type="button"
                    variant="secondary"
                    icon={ICONS.upload}
                    busy={uploading}
                    onClick={() => file.current?.click()}
                  >
                    Hochladen
                  </Button>
                  <input
                    ref={file}
                    type="file"
                    accept="image/*"
                    hidden
                    onChange={(event) => void upload(event.target.files?.[0])}
                  />
                </div>
              )}
            </Field>
            <Toggle
              label="Erreichbarkeit prüfen"
              description="Jede Minute anfragen und den Punkt grün oder rot zeigen."
              checked={item.ping}
              onChange={(ping) => set({ ping })}
            />
            {item.ping && (
              <Field
                label="Prüfen unter"
                hint="Leer: die Adresse oben. Nützlich, wenn die App nur intern antwortet."
              >
                {(id, describedBy) => (
                  <TextInput
                    id={id}
                    aria-describedby={describedBy}
                    value={item.ping_url}
                    placeholder={item.url || 'http://app.internal.example:8080'}
                    onChange={(event) => set({ ping_url: event.target.value })}
                  />
                )}
              </Field>
            )}
          </>
        )}

        {needsIntegration && (
          <Field label="Integration">
            {(id, describedBy) => (
              <>
                <Select
                  id={id}
                  aria-describedby={describedBy}
                  value={item.integration ?? ''}
                  onChange={(event) => set({ integration: event.target.value || null })}
                >
                  <option value="">Keine gewählt</option>
                  {choices.map((it) => (
                    <option key={it.id} value={it.id}>
                      {it.name}
                    </option>
                  ))}
                </Select>
                {!choices.length && (
                  <Hint className="mt-2">
                    Noch keine {KINDS[item.kind].label}-Integration. Leg sie in den Einstellungen
                    unter „Integrationen“ an.
                  </Hint>
                )}
              </>
            )}
          </Field>
        )}

        {item.kind === 'clock' && (
          <>
            <Toggle
              label="Sekunden"
              checked={flag('seconds')}
              onChange={(on) => option('seconds', on)}
            />
            <Toggle label="Datum" checked={flag('date')} onChange={(on) => option('date', on)} />
            <Field label="Zeitzone" hint="Leer: die des Geräts. Sonst z. B. America/New_York.">
              {(id, describedBy) => (
                <TextInput
                  id={id}
                  aria-describedby={describedBy}
                  value={text('timezone')}
                  onChange={(event) => option('timezone', event.target.value || undefined)}
                />
              )}
            </Field>
          </>
        )}

        {item.kind === 'weather' && (
          <>
            <Field label="Ort" hint="Nur der Name, der angezeigt wird.">
              {(id, describedBy) => (
                <TextInput
                  id={id}
                  aria-describedby={describedBy}
                  value={text('place')}
                  onChange={(event) => option('place', event.target.value)}
                />
              )}
            </Field>
            <div className="grid grid-cols-2 gap-3">
              {(['latitude', 'longitude'] as const).map((key) => (
                <Field key={key} label={key === 'latitude' ? 'Breitengrad' : 'Längengrad'}>
                  {(id, describedBy) => (
                    <TextInput
                      id={id}
                      aria-describedby={describedBy}
                      inputMode="decimal"
                      value={item.options[key] === undefined ? '' : String(item.options[key])}
                      onChange={(event) => {
                        const value = Number(event.target.value.replace(',', '.'));
                        option(
                          key,
                          event.target.value === '' || Number.isNaN(value) ? undefined : value,
                        );
                      }}
                    />
                  )}
                </Field>
              ))}
            </div>
            <Toggle
              label="Fahrenheit"
              checked={flag('fahrenheit')}
              onChange={(on) => option('fahrenheit', on)}
            />
            <Toggle
              label="Vorhersage"
              description="Die nächsten Tage, wenn die Kachel breit genug ist."
              checked={flag('forecast')}
              onChange={(on) => option('forecast', on)}
            />
          </>
        )}

        {item.kind === 'rss' && (
          <>
            <Field label="Feeds" hint="Eine Adresse pro Zeile, höchstens zehn.">
              {(id, describedBy) => (
                <TextArea
                  id={id}
                  aria-describedby={describedBy}
                  rows={4}
                  value={
                    Array.isArray(item.options.feeds)
                      ? (item.options.feeds as string[]).join('\n')
                      : ''
                  }
                  onChange={(event) =>
                    option(
                      'feeds',
                      event.target.value
                        .split('\n')
                        .map((line) => line.trim())
                        .filter(Boolean),
                    )
                  }
                />
              )}
            </Field>
            <Field label="Einträge">
              {(id, describedBy) => (
                <Select
                  id={id}
                  aria-describedby={describedBy}
                  value={String(item.options.max ?? 10)}
                  onChange={(event) => option('max', Number(event.target.value))}
                >
                  {[5, 10, 20, 30, 50].map((n) => (
                    <option key={n} value={n}>
                      {n}
                    </option>
                  ))}
                </Select>
              )}
            </Field>
            <Toggle
              label="Nur Überschriften"
              checked={flag('hide_summary')}
              onChange={(on) => option('hide_summary', on)}
            />
          </>
        )}

        {item.kind === 'loki' && (
          <>
            <div className="grid grid-cols-2 gap-3">
              <Field label="Zeitraum">
                {(id, describedBy) => (
                  <Select
                    id={id}
                    aria-describedby={describedBy}
                    value={String(item.options.hours ?? 24)}
                    onChange={(event) => option('hours', Number(event.target.value))}
                  >
                    {[
                      [1, '1 Stunde'],
                      [6, '6 Stunden'],
                      [24, '24 Stunden'],
                      [72, '3 Tage'],
                      [168, '7 Tage'],
                    ].map(([n, label]) => (
                      <option key={n} value={n}>
                        {label}
                      </option>
                    ))}
                  </Select>
                )}
              </Field>
              <Field label="Dienste">
                {(id, describedBy) => (
                  <Select
                    id={id}
                    aria-describedby={describedBy}
                    value={String(item.options.max ?? 8)}
                    onChange={(event) => option('max', Number(event.target.value))}
                  >
                    {[5, 8, 12, 20, 30].map((n) => (
                      <option key={n} value={n}>
                        {n}
                      </option>
                    ))}
                  </Select>
                )}
              </Field>
            </div>
            <Field
              label="Eigene Auswahl"
              hint={
                'Leer: error und critical aus level und severity. Sonst ein LogQL-Selektor, z. B. {job="docker", level="error"}.'
              }
            >
              {(id, describedBy) => (
                <TextInput
                  id={id}
                  aria-describedby={describedBy}
                  value={text('query')}
                  onChange={(event) => option('query', event.target.value)}
                />
              )}
            </Field>
          </>
        )}

        {item.kind === 'prometheus' && (
          <div className="grid grid-cols-2 gap-3">
            <Field label="Job" hint="Der von node_exporter.">
              {(id, describedBy) => (
                <TextInput
                  id={id}
                  aria-describedby={describedBy}
                  placeholder="node"
                  value={text('job')}
                  onChange={(event) => option('job', event.target.value)}
                />
              )}
            </Field>
            <Field label="Host-Label" hint="Wonach gruppiert wird.">
              {(id, describedBy) => (
                <TextInput
                  id={id}
                  aria-describedby={describedBy}
                  placeholder="host"
                  value={text('label')}
                  onChange={(event) => option('label', event.target.value)}
                />
              )}
            </Field>
          </div>
        )}

        {(item.kind === 'loki' || item.kind === 'prometheus') && (
          <Field
            label="Grafana"
            hint="Wohin der Titel führt, z. B. ein Dashboard. Leer: die Integration."
          >
            {(id, describedBy) => (
              <TextInput
                id={id}
                aria-describedby={describedBy}
                placeholder="https://grafana.example.com/d/…"
                value={text('link')}
                onChange={(event) => option('link', event.target.value)}
              />
            )}
          </Field>
        )}

        {item.kind === 'note' && (
          <Field label="Text">
            {(id, describedBy) => (
              <TextArea
                id={id}
                aria-describedby={describedBy}
                rows={5}
                value={text('text')}
                onChange={(event) => option('text', event.target.value)}
              />
            )}
          </Field>
        )}

        <div className="grid grid-cols-2 gap-3">
          {(['w', 'h'] as const).map((key) => (
            <Field key={key} label={key === 'w' ? 'Breite' : 'Höhe'}>
              {(id, describedBy) => (
                <Select
                  id={id}
                  aria-describedby={describedBy}
                  value={String(item[key])}
                  onChange={(event) => set({ [key]: Number(event.target.value) })}
                >
                  {SIZES.map((n) => (
                    <option key={n} value={n}>
                      {n} {n === 1 ? 'Feld' : 'Felder'}
                    </option>
                  ))}
                </Select>
              )}
            </Field>
          ))}
        </div>
        <button type="submit" hidden />
      </form>
    </Dialog>
  );
}
