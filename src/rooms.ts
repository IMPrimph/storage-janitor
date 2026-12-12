import {
  AppWindow,
  Archive,
  Box,
  Cloud,
  Code2,
  Download,
  EyeOff,
  FileText,
  HardDrive,
  Image,
  Layers,
  Mail,
  Music,
  ScrollText,
  Smartphone,
  Trash2,
  Users,
  type LucideIcon,
} from "lucide-react";

/** A category's colour and icon. `ink` is the text colour on top of the colour. */
export interface RoomStyle {
  color: string;
  ink: string;
  icon: LucideIcon;
}

// One saturated colour per category people recognise; the categories macOS lumps into
// "System Data" share one slate family so the bar reads them as a group. Green, amber
// and red are kept out: they mean "safe", "check first" and "danger" everywhere else.
const ROOM_STYLES: Record<string, RoomStyle> = {
  applications: { color: "#3E63DD", ink: "#FFFFFF", icon: AppWindow },
  documents: { color: "#978365", ink: "#FFFFFF", icon: FileText },
  downloads: { color: "#EF5F00", ink: "#FFFFFF", icon: Download },
  photos: { color: "#CF3897", ink: "#FFFFFF", icon: Image },
  music: { color: "#8E4EC6", ink: "#FFFFFF", icon: Music },
  icloud: { color: "#0D74CE", ink: "#FFFFFF", icon: Cloud },
  mail_messages: { color: "#0D7D72", ink: "#FFFFFF", icon: Mail },
  ios_backups: { color: "#5B5BD6", ink: "#FFFFFF", icon: Smartphone },
  developer: { color: "#107D98", ink: "#FFFFFF", icon: Code2 },
  trash: { color: "#AD7F58", ink: "#FFFFFF", icon: Trash2 },
  home_other: { color: "#C9A988", ink: "#2A1D12", icon: Box },
  other_users: { color: "#A18072", ink: "#FFFFFF", icon: Users },
  app_data: { color: "#5B5A63", ink: "#FFFFFF", icon: Layers },
  caches: { color: "#77757F", ink: "#FFFFFF", icon: Archive },
  logs: { color: "#9C9AA4", ink: "#18171C", icon: ScrollText },
  system_files: { color: "#46454D", ink: "#FFFFFF", icon: HardDrive },
  temporary: { color: "#107D98", ink: "#FFFFFF", icon: Archive },
  cloud: { color: "#0D74CE", ink: "#FFFFFF", icon: Cloud },
  system: { color: "#46454D", ink: "#FFFFFF", icon: HardDrive },
  macos: { color: "#26252B", ink: "#FFFFFF", icon: HardDrive },
  not_visible: { color: "#B8B6C0", ink: "#18171C", icon: EyeOff },
};

const FALLBACK: RoomStyle = { color: "#8B8D98", ink: "#FFFFFF", icon: Box };

export function roomStyle(id: string): RoomStyle {
  return ROOM_STYLES[id] ?? FALLBACK;
}
