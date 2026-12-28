import { Tag } from '@uwusuite/design';
import type { Item } from '../board';
import { Row, Settled, WidgetFrame } from './parts';
import { useWidget } from './useWidget';

interface Container {
  name: string;
  image: string;
  state: string;
  status: string;
  health: 'healthy' | 'unhealthy' | 'starting' | null;
}

interface Docker {
  containers: Container[];
  running: number;
  total: number;
  host: string | null;
}

function state(container: Container) {
  if (container.state !== 'running') return container.state === 'exited' ? 'offline' : 'error';
  if (container.health === 'unhealthy') return 'error';
  if (container.health === 'starting') return 'connecting';
  return 'online';
}

export function DockerWidget({ item, version }: { item: Item; version: number }) {
  const loaded = useWidget<Docker>(item.id, 15_000, version);
  return (
    <WidgetFrame
      title={item.name || (loaded.state === 'ok' && loaded.data.host) || 'Docker'}
      aside={
        loaded.state === 'ok' && (
          <Tag>
            {loaded.data.running}/{loaded.data.total} laufen
          </Tag>
        )
      }
    >
      <Settled loaded={loaded}>
        {({ containers }) => (
          <div className="dash-scroll -mx-1.5 h-full">
            {[...containers]
              .sort((a, b) => Number(state(a) === 'online') - Number(state(b) === 'online'))
              .map((container) => (
                <Row
                  key={container.name}
                  state={state(container)}
                  name={container.name}
                  note={
                    container.state === 'running'
                      ? container.status.replace(/^Up /, '')
                      : container.state
                  }
                />
              ))}
          </div>
        )}
      </Settled>
    </WidgetFrame>
  );
}
