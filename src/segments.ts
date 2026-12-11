import { windowsPC } from "./platform";
import type { Overview } from "./api";
import { formatBytes } from "./format";

/** One block of the whole-disk bar: a category, macOS, space we couldn't see, or free space. */
export interface Segment {
  id: string;
  name: string;
  description: string;
  bytes: number;
  kind: "category" | "macos" | "not_visible" | "free";
  systemData: boolean;
}

/**
 * Splits the whole disk into blocks that add up to its size: rooms people recognise
 * (largest first), then the rooms macOS calls System Data, then macOS itself, space
 * we couldn't look inside, and free space.
 */
export function diskSegments(overview: Overview): Segment[] {
  const categories = overview.categories.map<Segment>((category) => ({
    id: category.id,
    name: category.name,
    description: category.description,
    bytes: category.bytes,
    kind: "category",
    systemData: category.systemData,
  }));
  const segments = [
    ...categories.filter((segment) => !segment.systemData),
    ...categories.filter((segment) => segment.systemData),
  ];

  if (overview.notVisibleBytes > 0) {
    segments.push({
      id: "not_visible",
      // "Yet" is only true while Full Disk Access is off; with it on, nothing more can be read.
      name: windowsPC ? "Unmeasured space" : overview.fullDiskAccess === false ? "Not checked yet" : "Only macOS can read",
      description: windowsPC ? "Protected folders, filesystem overhead, skipped links and space outside the scan." : overview.fullDiskAccess === false
        ? "Folders macOS keeps private until you allow Full Disk Access (like Photos and Mail), plus macOS's own."
        : "Folders only macOS itself can read, like its own databases and other accounts' files.",
      bytes: overview.notVisibleBytes,
      kind: "not_visible",
      // Without access this may hold Photos or Mail, which macOS doesn't count as System Data.
      systemData: !windowsPC && overview.fullDiskAccess !== false,
    });
  }
  const disk = overview.disk;
  if (disk && !windowsPC) {
    const systemVolumes = disk.volumes.filter((volume) => volume.mountPoint !== "/System/Volumes/Data");
    const macosBytes =
      systemVolumes.reduce((sum, volume) => sum + volume.usedBytes, 0) + disk.otherVolumesBytes;
    const parts = systemVolumes
      .filter((volume) => volume.usedBytes > 0)
      .map((volume) => `${volume.label} ${formatBytes(volume.usedBytes)}`);
    if (disk.otherVolumesBytes > 0) parts.push(`other ${formatBytes(disk.otherVolumesBytes)}`);
    segments.push({
      id: "macos",
      name: "macOS",
      description: `The operating system and the volumes it keeps beside your files: ${parts.join(", ")}.`,
      bytes: macosBytes,
      kind: "macos",
      systemData: false,
    });
  }
  if (disk) {
    segments.push({
      id: "free",
      name: "Free",
      description: "Available for new files.",
      bytes: disk.freeBytes,
      kind: "free",
      systemData: false,
    });
  }
  return segments.filter((segment) => segment.bytes > 0);
}

/** What macOS calls System Data, as a size: "at least" while part of the disk hasn't been checked. */
export function systemDataSize(segments: Segment[]): string | null {
  const bytes = segments.filter((segment) => segment.systemData).reduce((sum, segment) => sum + segment.bytes, 0);
  if (bytes === 0) return null;
  const unchecked = segments.some((segment) => segment.kind === "not_visible" && !segment.systemData);
  return `${unchecked ? "at least " : ""}${formatBytes(bytes)}`;
}
