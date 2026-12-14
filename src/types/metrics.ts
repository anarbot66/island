export type IslandPosition = "top" | "left" | "right";

export interface SystemMetrics {
  cpuUsage: number;

  ramUsedMb: number;
  ramTotalMb: number;
  ramUsage: number;

  downloadBytesPerSec: number;
  uploadBytesPerSec: number;

  gpuUsage: number | null;
}

export const emptyMetrics: SystemMetrics = {
  cpuUsage: 0,
  ramUsedMb: 0,
  ramTotalMb: 0,
  ramUsage: 0,
  downloadBytesPerSec: 0,
  uploadBytesPerSec: 0,
  gpuUsage: null,
};