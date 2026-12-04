import { Button, ColorInput, Group, Stack, Switch, TextInput, Textarea } from '@mantine/core';
import { Extension } from 'shared';
import { useEffect, useState } from 'react';
import { axiosInstance } from '@/api/axios.ts';

type EmbedButton = { label: string; url: string; disabled: boolean };
type EmbedTextBlock = { content: string };
type EmbedField = { name: string; value: string; inline: boolean };
type EmbedGalleryImage = { url: string; description: string };
type EmbedSettings = {
  title: string;
  description: string;
  accent_color: number;
  image_url: string;
  spoiler: boolean;
  text_blocks: EmbedTextBlock[];
  fields: EmbedField[];
  gallery_images: EmbedGalleryImage[];
  footer: string;
  buttons: EmbedButton[];
};

const defaults: EmbedSettings = {
  title: 'Calagopus Panel',
  description: 'Manage your game servers from one place.',
  accent_color: 0x5865f2,
  image_url: '',
  spoiler: false,
  text_blocks: [],
  fields: [],
  gallery_images: [],
  footer: '',
  buttons: [],
};

const settingsUrl = '/api/admin/extensions/com.calagopus.discordcomponentembeds/settings';

function moveItem<T>(items: T[], index: number, direction: -1 | 1): T[] {
  const destination = index + direction;
  if (destination < 0 || destination >= items.length) return items;

  const reordered = [...items];
  [reordered[index], reordered[destination]] = [reordered[destination], reordered[index]];
  return reordered;
}

function ConfigurationPage() {
  const [settings, setSettings] = useState(defaults);
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [message, setMessage] = useState('');

  useEffect(() => {
    axiosInstance
      .get<EmbedSettings>(settingsUrl)
      .then(({ data }) => setSettings(data))
      .catch(() => setMessage('Could not load the saved embed settings.'))
      .finally(() => setLoading(false));
  }, []);

  const save = async () => {
    setSaving(true);
    setMessage('');
    try {
      const { data } = await axiosInstance.put<EmbedSettings>(settingsUrl, settings);
      setSettings(data);
      setMessage('Settings saved.');
    } catch (error) {
      setMessage(error instanceof Error ? error.message : 'Could not save settings.');
    } finally {
      setSaving(false);
    }
  };

  const updateButton = (index: number, patch: Partial<EmbedButton>) => {
    setSettings((current) => ({
      ...current,
      buttons: current.buttons.map((button, buttonIndex) =>
        buttonIndex === index ? { ...button, ...patch } : button,
      ),
    }));
  };

  const updateField = (index: number, patch: Partial<EmbedField>) => {
    setSettings((current) => ({
      ...current,
      fields: current.fields.map((field, fieldIndex) =>
        fieldIndex === index ? { ...field, ...patch } : field,
      ),
    }));
  };

  const updateTextBlock = (index: number, content: string) => {
    setSettings((current) => ({
      ...current,
      text_blocks: current.text_blocks.map((block, blockIndex) =>
        blockIndex === index ? { content } : block,
      ),
    }));
  };

  const updateGalleryImage = (index: number, patch: Partial<EmbedGalleryImage>) => {
    setSettings((current) => ({
      ...current,
      gallery_images: current.gallery_images.map((image, imageIndex) =>
        imageIndex === index ? { ...image, ...patch } : image,
      ),
    }));
  };

  return (
    <Stack maw={720} gap='md'>
      <TextInput
        label='Title'
        maxLength={200}
        value={settings.title}
        onChange={(event) => setSettings({ ...settings, title: event.currentTarget.value })}
      />
      <Textarea
        label='Description'
        description='Discord markdown is supported.'
        maxLength={1500}
        minRows={4}
        value={settings.description}
        onChange={(event) => setSettings({ ...settings, description: event.currentTarget.value })}
      />
      <ColorInput
        label='Accent color'
        format='hex'
        value={`#${settings.accent_color.toString(16).padStart(6, '0')}`}
        onChange={(value) => setSettings({
          ...settings,
          accent_color: Number.parseInt(value.slice(1), 16) || 0,
        })}
      />
      <TextInput
        label='Logo or image URL'
        placeholder='https://example.com/logo.png'
        value={settings.image_url}
        onChange={(event) => setSettings({ ...settings, image_url: event.currentTarget.value })}
      />
      <Switch
        label='Mark the component embed as a spoiler'
        checked={settings.spoiler}
        onChange={(event) => setSettings({ ...settings, spoiler: event.currentTarget.checked })}
      />

      <Stack gap='xs'>
        <h3>Markdown content</h3>
        <p>Each block becomes its own text section. Markdown is supported.</p>
        {settings.text_blocks.map((block, index) => (
          <Group key={index} align='end' wrap='wrap'>
            <Textarea
              label={`Content block ${index + 1}`}
              minRows={3}
              value={block.content}
              onChange={(event) => updateTextBlock(index, event.currentTarget.value)}
              style={{ flex: 1, minWidth: 280 }}
            />
            <Button
              variant='default'
              size='xs'
              aria-label={`Move content block ${index + 1} up`}
              disabled={index === 0}
              onClick={() => setSettings((current) => ({
                ...current,
                text_blocks: moveItem(current.text_blocks, index, -1),
              }))}
            >Up</Button>
            <Button
              variant='default'
              size='xs'
              aria-label={`Move content block ${index + 1} down`}
              disabled={index === settings.text_blocks.length - 1}
              onClick={() => setSettings((current) => ({
                ...current,
                text_blocks: moveItem(current.text_blocks, index, 1),
              }))}
            >Down</Button>
            <Button
              variant='default'
              aria-label={`Remove content block ${index + 1}`}
              onClick={() => setSettings({
                ...settings,
                text_blocks: settings.text_blocks.filter((_, blockIndex) => blockIndex !== index),
              })}
            >Remove</Button>
          </Group>
        ))}
        <Button
          variant='default'
          disabled={settings.text_blocks.length >= 30}
          onClick={() => setSettings({
            ...settings,
            text_blocks: [...settings.text_blocks, { content: '' }],
          })}
        >Add content block</Button>
      </Stack>

      <Stack gap='xs'>
        <h3>Fields</h3>
        <p>Inline fields share a compact Markdown row; Discord may wrap it to fit the client width.</p>
        {settings.fields.map((field, index) => (
          <Stack key={index} gap='xs' p='sm' style={{ border: '1px solid var(--mantine-color-default-border)' }}>
            <Group align='end' wrap='wrap'>
              <TextInput
                label={`Field ${index + 1} name`}
                maxLength={256}
                value={field.name}
                onChange={(event) => updateField(index, { name: event.currentTarget.value })}
                style={{ flex: 1, minWidth: 180 }}
              />
              <Switch
                label='Inline'
                checked={field.inline}
                onChange={(event) => updateField(index, { inline: event.currentTarget.checked })}
              />
              <Button
                variant='default'
                size='xs'
                aria-label={`Move field ${index + 1} up`}
                disabled={index === 0}
                onClick={() => setSettings((current) => ({
                  ...current,
                  fields: moveItem(current.fields, index, -1),
                }))}
              >Up</Button>
              <Button
                variant='default'
                size='xs'
                aria-label={`Move field ${index + 1} down`}
                disabled={index === settings.fields.length - 1}
                onClick={() => setSettings((current) => ({
                  ...current,
                  fields: moveItem(current.fields, index, 1),
                }))}
              >Down</Button>
              <Button
                variant='default'
                aria-label={`Remove field ${index + 1}`}
                onClick={() => setSettings({
                  ...settings,
                  fields: settings.fields.filter((_, fieldIndex) => fieldIndex !== index),
                })}
              >Remove</Button>
            </Group>
            <Textarea
              label='Value'
              maxLength={1024}
              minRows={2}
              value={field.value}
              onChange={(event) => updateField(index, { value: event.currentTarget.value })}
            />
          </Stack>
        ))}
        <Button
          variant='default'
          disabled={settings.fields.length >= 30}
          onClick={() => setSettings({
            ...settings,
            fields: [...settings.fields, { name: '', value: '', inline: false }],
          })}
        >Add field</Button>
      </Stack>

      <Stack gap='xs'>
        <h3>Media gallery</h3>
        {settings.gallery_images.map((image, index) => (
          <Group key={index} align='end' wrap='wrap'>
            <TextInput
              label={`Image ${index + 1} URL`}
              placeholder='https://example.com/image.webp'
              value={image.url}
              onChange={(event) => updateGalleryImage(index, { url: event.currentTarget.value })}
              style={{ flex: 1, minWidth: 220 }}
            />
            <TextInput
              label='Accessible description'
              maxLength={1024}
              value={image.description}
              onChange={(event) => updateGalleryImage(index, { description: event.currentTarget.value })}
              style={{ flex: 1, minWidth: 180 }}
            />
            <Button
              variant='default'
              size='xs'
              aria-label={`Move image ${index + 1} up`}
              disabled={index === 0}
              onClick={() => setSettings((current) => ({
                ...current,
                gallery_images: moveItem(current.gallery_images, index, -1),
              }))}
            >Up</Button>
            <Button
              variant='default'
              size='xs'
              aria-label={`Move image ${index + 1} down`}
              disabled={index === settings.gallery_images.length - 1}
              onClick={() => setSettings((current) => ({
                ...current,
                gallery_images: moveItem(current.gallery_images, index, 1),
              }))}
            >Down</Button>
            <Button
              variant='default'
              aria-label={`Remove image ${index + 1}`}
              onClick={() => setSettings({
                ...settings,
                gallery_images: settings.gallery_images.filter((_, imageIndex) => imageIndex !== index),
              })}
            >Remove</Button>
          </Group>
        ))}
        <Button
          variant='default'
          disabled={settings.gallery_images.length >= 10}
          onClick={() => setSettings({
            ...settings,
            gallery_images: [...settings.gallery_images, { url: '', description: '' }],
          })}
        >Add gallery image</Button>
      </Stack>

      <Textarea
        label='Footer'
        maxLength={1024}
        value={settings.footer}
        onChange={(event) => setSettings({ ...settings, footer: event.currentTarget.value })}
      />

      <Stack gap='xs'>
        <h3>Link buttons</h3>
        {settings.buttons.map((button, index) => (
          <Group key={index} align='end' wrap='wrap'>
            <TextInput
              label={`Button ${index + 1} label`}
              maxLength={80}
              value={button.label}
              onChange={(event) => updateButton(index, { label: event.currentTarget.value })}
              style={{ flex: 1 }}
            />
            <TextInput
              label='Destination URL'
              value={button.url}
              onChange={(event) => updateButton(index, { url: event.currentTarget.value })}
              style={{ flex: 2 }}
            />
            <Button
              variant='default'
              aria-label={`Remove button ${index + 1}`}
              onClick={() => setSettings({
                ...settings,
                buttons: settings.buttons.filter((_, buttonIndex) => buttonIndex !== index),
              })}
            >
              Remove
            </Button>
            <Button
              variant='default'
              size='xs'
              aria-label={`Move button ${index + 1} up`}
              disabled={index === 0}
              onClick={() => setSettings((current) => ({
                ...current,
                buttons: moveItem(current.buttons, index, -1),
              }))}
            >Up</Button>
            <Button
              variant='default'
              size='xs'
              aria-label={`Move button ${index + 1} down`}
              disabled={index === settings.buttons.length - 1}
              onClick={() => setSettings((current) => ({
                ...current,
                buttons: moveItem(current.buttons, index, 1),
              }))}
            >Down</Button>
            <Switch
              label='Disabled'
              checked={button.disabled}
              onChange={(event) => updateButton(index, { disabled: event.currentTarget.checked })}
            />
          </Group>
        ))}
        <Button
          variant='default'
          disabled={settings.buttons.length >= 5}
          onClick={() => setSettings({
            ...settings,
            buttons: [...settings.buttons, { label: '', url: '', disabled: false }],
          })}
        >
          Add link button
        </Button>
      </Stack>
      <Group>
        <Button onClick={save} loading={saving} disabled={loading}>Save</Button>
        {message && <span role='status'>{message}</span>}
      </Group>
      <p>The configured embed is added to the panel root URL.</p>
    </Stack>
  );
}

class DiscordComponentEmbeds extends Extension {
  constructor() {
    super();
    this.cardConfigurationPage = ConfigurationPage;
  }
}

export default new DiscordComponentEmbeds();