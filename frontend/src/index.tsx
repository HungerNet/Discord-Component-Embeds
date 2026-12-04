import { Extension } from 'shared';
import DiscordEmbedBuilder from './DiscordEmbedBuilder.tsx';

class DiscordComponentEmbeds extends Extension {
  constructor() {
    super();
    this.cardConfigurationPage = DiscordEmbedBuilder;
  }
}

export default new DiscordComponentEmbeds();
