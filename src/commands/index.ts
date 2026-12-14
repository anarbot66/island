
import { systemCommands } from "./system";
import { windowsCommands } from "./windows";
import { personalizationCommands } from "./personalization";
import { fileCommands } from "./files";

import type { IslandCommand } from "./types";

export type {
  CommandCategory,
  CommandConfirmation,
  CommandType,
  IslandCommand,
} from "./types";

export { outputCommands } from "./output";
export type { OutputCommand } from "./output";

export const commands: IslandCommand[] = [
  ...systemCommands,
  ...windowsCommands,
  ...personalizationCommands,
  ...fileCommands,
];
