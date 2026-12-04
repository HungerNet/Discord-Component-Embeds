import { Button, ColorInput, Group, Stack, TextInput, Textarea } from '@mantine/core';
import { Extension } from 'shared';
import { useEffect, useState } from 'react';
import { axiosInstance } from '@/api/axios.ts';

type EmbedButton = { label: string; url: string };
type EmbedSettings = {
  title: string;
  description: string;
  accent_color: number;
  image_url: string;
  buttons: EmbedButton[];
};

const defaults: EmbedSettings = {
  title: 'Calagopus Panel',
  description: 'Manage your game servers from one place.',
  accent_color: 0x5865f2,
  image_url: '',
  buttons: [],
};

const settingsUrl = '/api/admin/extensions/com.calagopus.discordcomponentembeds/settings';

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
      <Stack gap='xs'>
        {settings.buttons.map((button, index) => (
          <Group key={index} align='end' wrap='nowrap'>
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
          </Group>
        ))}
        <Button
          variant='default'
          disabled={settings.buttons.length >= 5}
          onClick={() => setSettings({
            ...settings,
            buttons: [...settings.buttons, { label: '', url: '' }],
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