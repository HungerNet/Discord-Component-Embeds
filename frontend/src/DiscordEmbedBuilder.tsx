import {
  Badge,
  Button,
  ColorInput,
  Group,
  Loader,
  Paper,
  NumberInput,
  SegmentedControl,
  Select,
  SimpleGrid,
  Stack,
  Switch,
  Text,
  TextInput,
  Textarea,
} from '@mantine/core';
import { IconArrowDown, IconArrowUp, IconDeviceFloppy, IconEye, IconPlayerPlay, IconPlus, IconRefresh, IconTrash } from '@tabler/icons-react';
import { useCallback, useEffect, useMemo, useState } from 'react';
import ReactMarkdown, { type Components } from 'react-markdown';
import { axiosInstance, httpErrorToHuman } from '@/api/axios.ts';

type EmbedButton = { label: string; url: string; emoji: string; disabled: boolean; id: number | null };
type SectionAccessory =
  | { kind: 'button'; button: EmbedButton }
  | { kind: 'thumbnail'; url: string; description: string; spoiler: boolean };
type MediaGalleryItem = { url: string; description: string; spoiler: boolean };
type EmbedBlock =
  | { kind: 'text_display'; content: string }
  | { kind: 'section'; texts: string[]; accessory: SectionAccessory }
  | { kind: 'media_gallery'; items: MediaGalleryItem[] }
  | { kind: 'separator'; divider: boolean; spacing: 1 | 2 }
  | { kind: 'action_row'; buttons: EmbedButton[] };
type EmbedSettings = {
  title: string;
  description: string;
  accent_color: number;
  image_url: string;
  spoiler: boolean;
  blocks: EmbedBlock[];
};
type BlockKind = EmbedBlock['kind'];

const defaults: EmbedSettings = {
  title: 'Calagopus Panel',
  description: 'Manage your game servers from one place.',
  accent_color: 0x5865f2,
  image_url: '',
  spoiler: false,
  blocks: [],
};

const settingsUrl = '/api/admin/extensions/dev.hungernet.discordcomponentembeds/settings';
const blockKinds: { value: BlockKind; label: string }[] = [
  { value: 'text_display', label: 'Text Display' },
  { value: 'section', label: 'Section' },
  { value: 'media_gallery', label: 'Media Gallery' },
  { value: 'separator', label: 'Separator' },
  { value: 'action_row', label: 'Action Row' },
];

function blankButton(): EmbedButton {
  return { label: '', url: '', emoji: '', disabled: false, id: null };
}

function createBlock(kind: BlockKind): EmbedBlock {
  switch (kind) {
    case 'text_display':
      return { kind, content: '' };
    case 'section':
      return {
        kind,
        texts: [''],
        accessory: { kind: 'button', button: blankButton() },
      };
    case 'media_gallery':
      return { kind, items: [] };
    case 'separator':
      return { kind, divider: true, spacing: 1 };
    case 'action_row':
      return { kind, buttons: [blankButton()] };
  }
}

function moveItem<T>(items: T[], index: number, direction: -1 | 1): T[] {
  const destination = index + direction;
  if (destination < 0 || destination >= items.length) return items;

  const reordered = [...items];
  [reordered[index], reordered[destination]] = [reordered[destination], reordered[index]];
  return reordered;
}

function blockComponentCount(block: EmbedBlock): number {
  switch (block.kind) {
    case 'text_display':
      return block.content.trim() ? 1 : 0;
    case 'separator':
      return 1;
    case 'section':
      return 1 + block.texts.length + (block.accessory ? 1 : 0);
    case 'media_gallery':
      return 1;
    case 'action_row':
      return 1 + block.buttons.length;
  }
}

// Following a preview link in the same tab would discard unsaved edits.
const markdownComponents: Components = {
  a: ({ href, children }) => <a href={href} target='_blank' rel='noopener noreferrer'>{children}</a>,
};

function Markdown({ content }: { content: string }) {
  return (
    <div className='discord-markdown'>
      <ReactMarkdown components={markdownComponents}>{content}</ReactMarkdown>
    </div>
  );
}

function EmojiPreview({ emoji }: { emoji: string }) {
  const custom = emoji.trim().match(/^<(a?):([^:]+):(\d+)>$/);
  if (!custom) return <span>{emoji}</span>;

  const [, animated, name, id] = custom;
  return (
    <img
      className='discord-preview-emoji'
      src={`https://cdn.discordapp.com/emojis/${id}.${animated ? 'gif' : 'png'}`}
      alt={`:${name}:`}
    />
  );
}

function ButtonPreview({ button }: { button: EmbedButton }) {
  const label = button.label || (button.emoji ? '' : 'Link button');
  return (
    <div className={button.disabled ? 'discord-preview-button disabled' : 'discord-preview-button'}>
      {button.emoji && <EmojiPreview emoji={button.emoji} />}
      {label}
    </div>
  );
}

function AccessoryPreview({ accessory }: { accessory: SectionAccessory }) {
  if (accessory.kind === 'button') {
    return <ButtonPreview button={accessory.button} />;
  }
  if (!accessory.url) return <div className='discord-preview-accessory empty'>Thumbnail</div>;
  return <div className='discord-preview-accessory'><PreviewImage url={accessory.url} description={accessory.description} spoiler={accessory.spoiler} /></div>;
}

function PreviewImage({ url, description, spoiler = false }: { url: string; description?: string; spoiler?: boolean }) {
  if (!url) return <div className='discord-preview-accessory empty'>Image preview</div>;
  return (
    <figure className={spoiler ? 'discord-preview-image spoiler' : 'discord-preview-image'}>
      <img src={url} alt={description || ''} />
      {description && <figcaption>{description}</figcaption>}
    </figure>
  );
}

function GalleryMediaPreview({ item }: { item: MediaGalleryItem }) {
  const path = item.url.split(/[?#]/, 1)[0].toLowerCase();
  const isVideo = /\.(mp4|webm|mov)$/.test(path);

  // The panel's Content-Security-Policy only allows same-origin media, so remote videos cannot play here.
  if (isVideo) {
    return (
      <figure className={item.spoiler ? 'discord-preview-image spoiler' : 'discord-preview-image'}>
        <a className='discord-preview-video' href={item.url} target='_blank' rel='noopener noreferrer'>
          <IconPlayerPlay size={24} />
          <span>{path.split('/').pop()}</span>
        </a>
        {item.description && <figcaption>{item.description}</figcaption>}
      </figure>
    );
  }

  return <PreviewImage url={item.url} description={item.description} spoiler={item.spoiler} />;
}

function PreviewBlock({ block }: { block: EmbedBlock }) {
  switch (block.kind) {
    case 'text_display':
      return block.content ? <Markdown content={block.content} /> : null;
    case 'section':
      return (
        <div className='discord-preview-section'>
          <div>
            <Stack gap='xs'>
              {block.texts.map((content, index) => content
                ? <Markdown content={content} key={index} />
                : <Text c='dimmed' key={index}>Section text {index + 1}</Text>)}
            </Stack>
          </div>
          <AccessoryPreview accessory={block.accessory} />
        </div>
      );
    case 'media_gallery':
      return (
        <div className='discord-preview-gallery'>
          {block.items.map((item, index) => <GalleryMediaPreview key={index} item={item} />)}
        </div>
      );
    case 'separator':
      return <div className={`discord-preview-separator spacing-${block.spacing}`} data-divider={block.divider} />;
    case 'action_row':
      return (
        <div className='discord-preview-actions'>
          {block.buttons.map((button, index) => <ButtonPreview button={button} key={index} />)}
        </div>
      );
  }
}

function toHex(color: number) {
  return `#${color.toString(16).padStart(6, '0')}`;
}

/** Reads `#rrggbb` or the short `#rgb`, with or without `#`. Anything else is `null`. */
function parseHex(text: string): number | null {
  const digits = /^#?([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(text.trim())?.[1];
  if (!digits) return null;
  return Number.parseInt(digits.length === 3 ? digits.replace(/./g, '$&$&') : digits, 16);
}

function AccentColorInput({ value, onChange }: { value: number; onChange: (value: number) => void }) {
  // What is being typed, until it is a complete color or the field is left.
  const [draft, setDraft] = useState<string | null>(null);

  return (
    <ColorInput
      label='Accent color'
      format='hex'
      value={draft ?? toHex(value)}
      onChange={(text) => {
        const color = parseHex(text);
        if (color !== null) onChange(color);
        setDraft(color !== null && toHex(color) === text.toLowerCase() ? null : text);
      }}
      onBlur={() => setDraft(null)}
    />
  );
}

function DiscordPreview({ settings }: { settings: EmbedSettings }) {
  const [revealed, setRevealed] = useState(false);
  const accent = toHex(settings.accent_color);

  return (
    <Paper className='discord-preview-shell' p='md' radius='sm'>
      <Group justify='space-between' mb='sm'>
        <Group gap={8}>
          <IconEye size={16} />
          <Text size='sm' fw={600}>Live preview</Text>
        </Group>
        <Badge variant='light' color='gray'>Discord unfurl</Badge>
      </Group>
      <div className='discord-preview-chat'>
        <div className={settings.spoiler && !revealed ? 'discord-preview-card spoiler' : 'discord-preview-card'} style={{ borderLeftColor: accent }}>
          {settings.spoiler && !revealed && (
            <button type='button' className='discord-spoiler-reveal' onClick={() => setRevealed(true)}>
              Reveal spoiler preview
            </button>
          )}
          <div className='discord-preview-body'>
            <div className='discord-preview-section'>
              <div><Markdown content={`# ${settings.title || 'Panel title'}`} /></div>
              {settings.image_url && <PreviewImage url={settings.image_url} />}
            </div>
            {settings.description && <Markdown content={settings.description} />}
            <Stack gap='sm'>
              {settings.blocks.map((block, index) => <PreviewBlock block={block} key={index} />)}
            </Stack>
          </div>
        </div>
        <Text size='xs' c='dimmed' mt='xs'>Preview approximation; Discord may wrap text and media differently.</Text>
      </div>
    </Paper>
  );
}

function IconAction({
  label,
  disabled,
  onClick,
  children,
}: {
  label: string;
  disabled?: boolean;
  onClick: () => void;
  children: React.ReactNode;
}) {
  return (
    <Button
      type='button'
      variant='subtle'
      color='gray'
      size='compact-sm'
      aria-label={label}
      title={label}
      disabled={disabled}
      onClick={onClick}
    >
      {children}
    </Button>
  );
}

function ButtonEditor({
  button,
  onChange,
}: {
  button: EmbedButton;
  onChange: (button: EmbedButton) => void;
}) {
  return (
    <Stack gap='xs'>
      <SimpleGrid cols={{ base: 1, sm: 2 }} spacing='xs'>
        <TextInput
          label='Label (optional when using emoji)'
          maxLength={80}
          value={button.label}
          onChange={(event) => onChange({ ...button, label: event.currentTarget.value })}
        />
        <TextInput
          label='Link URL'
          placeholder='https://example.com'
          value={button.url}
          onChange={(event) => onChange({ ...button, url: event.currentTarget.value })}
        />
        <TextInput
          label='Emoji (Unicode or <:name:id>)'
          value={button.emoji}
          onChange={(event) => onChange({ ...button, emoji: event.currentTarget.value })}
        />
        <NumberInput
          label='Component ID (optional)'
          min={0}
          max={4294967295}
          allowDecimal={false}
          value={button.id ?? ''}
          onChange={(value) => onChange({ ...button, id: typeof value === 'number' ? value : null })}
        />
        <Switch
          label='Disabled'
          checked={button.disabled}
          onChange={(event) => onChange({ ...button, disabled: event.currentTarget.checked })}
        />
      </SimpleGrid>
    </Stack>
  );
}

function BlockEditor({
  block,
  index,
  total,
  mediaCount,
  onChange,
  onMove,
  onRemove,
}: {
  block: EmbedBlock;
  index: number;
  total: number;
  mediaCount: number;
  onChange: (block: EmbedBlock) => void;
  onMove: (direction: -1 | 1) => void;
  onRemove: () => void;
}) {
  const title = blockKinds.find(({ value }) => value === block.kind)?.label ?? block.kind;
  const patch = <T extends EmbedBlock>(value: T, changes: Partial<T>) => onChange({ ...value, ...changes });

  return (
    <Paper withBorder p='sm' radius='sm'>
      <Group justify='space-between' mb='sm'>
        <Group gap='xs'>
          <Badge variant='light' color='gray'>{String(index + 1).padStart(2, '0')}</Badge>
          <Text size='sm' fw={600}>{title}</Text>
        </Group>
        <Group gap={2}>
          <IconAction label='Move component up' disabled={index === 0} onClick={() => onMove(-1)}><IconArrowUp size={16} /></IconAction>
          <IconAction label='Move component down' disabled={index === total - 1} onClick={() => onMove(1)}><IconArrowDown size={16} /></IconAction>
          <IconAction label='Remove component' onClick={onRemove}><IconTrash size={16} /></IconAction>
        </Group>
      </Group>

      {block.kind === 'text_display' && (
        <Textarea
          label='Discord Markdown'
          placeholder={'## Heading\nWrite your content…'}
          minRows={3}
          autosize
          maxRows={10}
          value={block.content}
          onChange={(event) => patch(block, { content: event.currentTarget.value })}
        />
      )}

      {block.kind === 'section' && (
        <Stack gap='sm'>
          {block.texts.map((content, textIndex) => (
            <Group key={textIndex} align='end' wrap='wrap'>
              <Textarea
                label={`Text Display ${textIndex + 1} of ${block.texts.length}`}
                placeholder={'## Section heading\nSection details…'}
                minRows={2}
                autosize
                maxRows={6}
                value={content}
                onChange={(event) => {
                  const texts = [...block.texts];
                  texts[textIndex] = event.currentTarget.value;
                  patch(block, { texts });
                }}
                style={{ flex: 1, minWidth: 240 }}
              />
              <Group gap={2}>
                <IconAction label='Move Section text up' disabled={textIndex === 0} onClick={() => patch(block, { texts: moveItem(block.texts, textIndex, -1) })}><IconArrowUp size={16} /></IconAction>
                <IconAction label='Move Section text down' disabled={textIndex === block.texts.length - 1} onClick={() => patch(block, { texts: moveItem(block.texts, textIndex, 1) })}><IconArrowDown size={16} /></IconAction>
                <IconAction label='Remove Section text' disabled={block.texts.length <= 1} onClick={() => patch(block, { texts: block.texts.filter((_, currentIndex) => currentIndex !== textIndex) })}><IconTrash size={16} /></IconAction>
              </Group>
            </Group>
          ))}
          <Button type='button' variant='default' leftSection={<IconPlus size={16} />} disabled={block.texts.length >= 3} onClick={() => patch(block, { texts: [...block.texts, ''] })}>
            Add Section text ({block.texts.length}/3)
          </Button>
          <Select
            label='Accessory type'
            data={[{ value: 'button', label: 'Link Button' }, { value: 'thumbnail', label: 'Thumbnail' }]}
            value={block.accessory.kind}
            onChange={(value) => {
              const accessory: SectionAccessory = value === 'button'
                ? { kind: 'button', button: blankButton() }
                : value === 'thumbnail'
                  ? { kind: 'thumbnail', url: '', description: '', spoiler: false }
                  : block.accessory;
              patch(block, { accessory });
            }}
          />
          {block.accessory?.kind === 'button' && (
            <ButtonEditor
              button={block.accessory.button}
              onChange={(button) => patch(block, { accessory: { kind: 'button', button } })}
            />
          )}
          {block.accessory?.kind === 'thumbnail' && (
            <MediaFields
              url={block.accessory.url}
              description={block.accessory.description}
              spoiler={block.accessory.spoiler}
              onChange={(changes) => patch(block, {
                accessory: { ...block.accessory as Extract<SectionAccessory, { kind: 'thumbnail' }>, ...changes },
              })}
            />
          )}
        </Stack>
      )}

      {block.kind === 'media_gallery' && (
        <Stack gap='sm'>
          {block.items.map((item, itemIndex) => (
            <Group key={itemIndex} align='end' wrap='wrap'>
              <TextInput
                label={`Media URL ${itemIndex + 1}`}
                placeholder='https://example.com/image.webp or video.mp4'
                value={item.url}
                onChange={(event) => {
                  const items = [...block.items];
                  items[itemIndex] = { ...item, url: event.currentTarget.value };
                  patch(block, { items });
                }}
                style={{ flex: 2, minWidth: 220 }}
              />
              <TextInput
                label='Description (optional)'
                maxLength={1024}
                value={item.description}
                onChange={(event) => {
                  const items = [...block.items];
                  items[itemIndex] = { ...item, description: event.currentTarget.value };
                  patch(block, { items });
                }}
                style={{ flex: 1, minWidth: 180 }}
              />
              <Switch
                label='Spoiler'
                checked={item.spoiler}
                onChange={(event) => {
                  const items = [...block.items];
                  items[itemIndex] = { ...item, spoiler: event.currentTarget.checked };
                  patch(block, { items });
                }}
              />
              <Group gap={2}>
                <IconAction label='Move media up' disabled={itemIndex === 0} onClick={() => patch(block, { items: moveItem(block.items, itemIndex, -1) })}><IconArrowUp size={16} /></IconAction>
                <IconAction label='Move media down' disabled={itemIndex === block.items.length - 1} onClick={() => patch(block, { items: moveItem(block.items, itemIndex, 1) })}><IconArrowDown size={16} /></IconAction>
                <IconAction label='Remove media' onClick={() => patch(block, { items: block.items.filter((_, currentIndex) => currentIndex !== itemIndex) })}><IconTrash size={16} /></IconAction>
              </Group>
            </Group>
          ))}
          <Button
            type='button'
            variant='default'
            leftSection={<IconPlus size={16} />}
            disabled={mediaCount >= 10}
            onClick={() => patch(block, { items: [...block.items, { url: '', description: '', spoiler: false }] })}
          >Add media item ({mediaCount}/10 total)</Button>
        </Stack>
      )}

      {block.kind === 'separator' && (
        <Group justify='space-between' align='end'>
          <Switch
            label='Show divider line'
            checked={block.divider}
            onChange={(event) => patch(block, { divider: event.currentTarget.checked })}
          />
          <SegmentedControl
            aria-label='Separator spacing'
            value={String(block.spacing)}
            onChange={(value) => patch(block, { spacing: Number(value) as 1 | 2 })}
            data={[{ label: 'Small', value: '1' }, { label: 'Large', value: '2' }]}
          />
        </Group>
      )}

      {block.kind === 'action_row' && (
        <Stack gap='sm'>
          {block.buttons.map((button, buttonIndex) => (
            <Paper key={buttonIndex} withBorder p='xs' radius='sm'>
              <Group justify='space-between' mb='xs'>
                <Text size='xs' fw={600}>Link button {buttonIndex + 1}</Text>
                <Group gap={2}>
                  <IconAction label='Move button up' disabled={buttonIndex === 0} onClick={() => patch(block, { buttons: moveItem(block.buttons, buttonIndex, -1) })}><IconArrowUp size={16} /></IconAction>
                  <IconAction label='Move button down' disabled={buttonIndex === block.buttons.length - 1} onClick={() => patch(block, { buttons: moveItem(block.buttons, buttonIndex, 1) })}><IconArrowDown size={16} /></IconAction>
                  <IconAction
                    label={block.buttons.length === 1 ? 'Remove Action Row' : 'Remove button'}
                    onClick={() => {
                      if (block.buttons.length === 1) {
                        onRemove();
                      } else {
                        patch(block, { buttons: block.buttons.filter((_, currentIndex) => currentIndex !== buttonIndex) });
                      }
                    }}
                  ><IconTrash size={16} /></IconAction>
                </Group>
              </Group>
              <ButtonEditor button={button} onChange={(next) => {
                const buttons = [...block.buttons];
                buttons[buttonIndex] = next;
                patch(block, { buttons });
              }} />
            </Paper>
          ))}
          <Button
            type='button'
            variant='default'
            leftSection={<IconPlus size={16} />}
            disabled={block.buttons.length >= 5}
            onClick={() => patch(block, { buttons: [...block.buttons, blankButton()] })}
          >Add button ({block.buttons.length}/5)</Button>
        </Stack>
      )}
    </Paper>
  );
}

function MediaFields({
  url,
  description,
  spoiler,
  onChange,
}: {
  url: string;
  description: string;
  spoiler: boolean;
  onChange: (changes: { url?: string; description?: string; spoiler?: boolean }) => void;
}) {
  return (
    <Stack gap='xs'>
      <TextInput
        label='Media URL'
        placeholder='https://example.com/image.webp'
        value={url}
        onChange={(event) => onChange({ url: event.currentTarget.value })}
      />
      <TextInput
        label='Description (optional)'
        maxLength={1024}
        value={description}
        onChange={(event) => onChange({ description: event.currentTarget.value })}
      />
      <Switch label='Spoiler media' checked={spoiler} onChange={(event) => onChange({ spoiler: event.currentTarget.checked })} />
    </Stack>
  );
}

export default function DiscordEmbedBuilder() {
  const [settings, setSettings] = useState<EmbedSettings>(defaults);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState('');
  const [saving, setSaving] = useState(false);
  const [message, setMessage] = useState('');
  const [nextBlockKind, setNextBlockKind] = useState<BlockKind | null>('text_display');

  const load = useCallback(() => {
    setLoading(true);
    setLoadError('');
    axiosInstance
      .get<EmbedSettings>(settingsUrl)
      .then(({ data }) => setSettings({ ...defaults, ...data, blocks: data.blocks ?? [] }))
      .catch((error) => setLoadError(httpErrorToHuman(error)))
      .finally(() => setLoading(false));
  }, []);

  useEffect(load, [load]);

  const mediaCount = useMemo(() => settings.blocks.reduce(
    (total, block) => total + (block.kind === 'media_gallery' ? block.items.length : 0),
    0,
  ), [settings.blocks]);

  const componentCount = useMemo(() => 1
    + (settings.image_url ? 3 : 1)
    + (settings.description.trim() ? 1 : 0)
    + settings.blocks.reduce((total, block) => total + blockComponentCount(block), 0), [settings]);

  const save = async () => {
    setSaving(true);
    setMessage('');
    try {
      const { data } = await axiosInstance.put<EmbedSettings>(settingsUrl, settings);
      setSettings({ ...defaults, ...data, blocks: data.blocks ?? [] });
      setMessage('Saved.');
    } catch (error) {
      setMessage(httpErrorToHuman(error));
    } finally {
      setSaving(false);
    }
  };

  const replaceBlock = (index: number, block: EmbedBlock) => {
    setSettings((current) => ({
      ...current,
      blocks: current.blocks.map((item, itemIndex) => itemIndex === index ? block : item),
    }));
  };

  const addBlock = () => {
    if (!nextBlockKind) return;
    setSettings((current) => ({ ...current, blocks: [...current.blocks, createBlock(nextBlockKind)] }));
  };

  // Editing the defaults after a failed load would overwrite the saved embed.
  if (loading || loadError) {
    return (
      <Paper withBorder p='xl' radius='sm' ta='center'>
        {loading ? <Loader aria-label='Loading embed settings' /> : (
          <Stack align='center' gap='sm'>
            <Text fw={600}>Could not load the saved embed</Text>
            <Text role='alert' size='sm' c='red'>{loadError}</Text>
            <Button variant='default' leftSection={<IconRefresh size={16} />} onClick={load}>Try again</Button>
          </Stack>
        )}
      </Paper>
    );
  }

  return (
    <Stack gap='lg' className='discord-embed-builder'>
      <Group justify='space-between' align='center'>
        <div>
          <Text size='lg' fw={700}>Discord Component Embed</Text>
          <Text size='sm' c='dimmed'>Build the panel’s Discord unfurl from supported Discord components.</Text>
        </div>
        <Group gap='sm'>
          <Badge color={componentCount > 40 ? 'red' : 'gray'} variant='light'>{componentCount}/40 components</Badge>
          <Button leftSection={<IconDeviceFloppy size={16} />} onClick={save} loading={saving} disabled={componentCount > 40}>Save</Button>
        </Group>
      </Group>

      <SimpleGrid cols={{ base: 1, xl: 2 }} spacing='lg' verticalSpacing='lg'>
        <Stack gap='md'>
          <Paper withBorder p='md' radius='sm'>
            <Stack gap='sm'>
              <Text fw={600}>Container</Text>
              <TextInput
                label='Title'
                maxLength={200}
                value={settings.title}
                onChange={(event) => setSettings({ ...settings, title: event.currentTarget.value })}
              />
              <Textarea
                label='Description'
                maxLength={1500}
                minRows={2}
                autosize
                maxRows={6}
                value={settings.description}
                onChange={(event) => setSettings({ ...settings, description: event.currentTarget.value })}
              />
              <SimpleGrid cols={{ base: 1, sm: 2 }} spacing='sm'>
                <AccentColorInput
                  value={settings.accent_color}
                  onChange={(accent_color) => setSettings((current) => ({ ...current, accent_color }))}
                />
                <TextInput
                  label='Title thumbnail URL (optional)'
                  placeholder='https://example.com/thumbnail.png'
                  value={settings.image_url}
                  onChange={(event) => setSettings({ ...settings, image_url: event.currentTarget.value })}
                />
              </SimpleGrid>
              <Switch
                label='Spoiler the whole embed'
                checked={settings.spoiler}
                onChange={(event) => setSettings({ ...settings, spoiler: event.currentTarget.checked })}
              />
            </Stack>
          </Paper>

          <Group align='end' grow>
            <Select
              label='Add component'
              data={blockKinds}
              value={nextBlockKind}
              onChange={(value) => setNextBlockKind(value as BlockKind | null)}
              allowDeselect={false}
            />
            <Button leftSection={<IconPlus size={16} />} variant='default' onClick={addBlock} disabled={!nextBlockKind}>Add</Button>
          </Group>

          <Stack gap='sm'>
            {settings.blocks.length === 0 && (
              <Paper withBorder p='xl' radius='sm' ta='center'>
                <Text fw={600}>Start with a component</Text>
                <Text size='sm' c='dimmed'>Add text, a section, media, a separator, or link buttons.</Text>
              </Paper>
            )}
            {settings.blocks.map((block, index) => (
              <BlockEditor
                key={`${block.kind}-${index}`}
                block={block}
                index={index}
                total={settings.blocks.length}
                mediaCount={mediaCount}
                onChange={(next) => replaceBlock(index, next)}
                onMove={(direction) => setSettings((current) => ({
                  ...current,
                  blocks: moveItem(current.blocks, index, direction),
                }))}
                onRemove={() => setSettings((current) => ({
                  ...current,
                  blocks: current.blocks.filter((_, currentIndex) => currentIndex !== index),
                }))}
              />
            ))}
          </Stack>
        </Stack>

        <Stack gap='md'>
          <DiscordPreview settings={settings} />
          <Paper withBorder p='md' radius='sm'>
            <Group justify='space-between'>
              <Text size='sm' fw={600}>Payload budget</Text>
              <Badge color={mediaCount > 10 ? 'red' : 'gray'} variant='light'>{mediaCount}/10 gallery items</Badge>
            </Group>
            <Text size='xs' c='dimmed' mt='xs'>Discord accepts at most 40 components (including the Container), 10 gallery items, and 3,000 payload bytes. Save validates exact limits.</Text>
          </Paper>
          {message && <Text role='status' size='sm' c={message === 'Saved.' ? 'teal' : 'red'}>{message}</Text>}
        </Stack>
      </SimpleGrid>
    </Stack>
  );
}