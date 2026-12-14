
export type CommandCategory =
  | "system"
  | "windows"
  | "personalization"
  | "hardware"
  | "audio"
  | "network"
  | "files"
  | "developer"
  | "applications"
  | "security"
  | "accessibility"
  | "power"
  | "media"
  | "utilities";

export type CommandConfirmation = "none" | "required";

export type CommandType = "open" | "execute" | "control";

export type IslandCommand = {
  id: string;
  title: string;
  subtitle: string;
  action: string;
  category: CommandCategory;
  keywords: string[];
  confirmation: CommandConfirmation;

  type?: CommandType;
  requiresAdmin?: boolean;

  availability?: {
    executable?: string;
    uri?: string;
  };
};
