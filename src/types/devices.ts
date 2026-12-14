export interface HidDeviceInfo {
  name: string;
  manufacturer: string;
  vendorId: number;
  productId: number;
  interfaceNumber: number;
  usagePage: number;
  usage: number;
  path: string;
  deviceType: string;
}