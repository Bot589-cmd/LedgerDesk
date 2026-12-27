/**
 * Direct Web Bluetooth ESC/POS thermal printer streamer with chunked writes,
 * reconnect, and bounded retry — zero intermediate PDF required.
 * Works on Android Chrome/WebView with Web Bluetooth enabled; on desktop
 * LAN printers, use Rust `print_escpos_tcp` (raw port 9100).
 */

interface BtDeviceLike {
  name?: string;
  gatt?: {
    connected: boolean;
    connect: () => Promise<{
      getPrimaryServices: () => Promise<
        Array<{
          getCharacteristics: () => Promise<
            Array<{
              properties: { write?: boolean; writeWithoutResponse?: boolean };
              writeValue: (data: BufferSource) => Promise<void>;
              writeValueWithoutResponse?: (data: BufferSource) => Promise<void>;
            }>
          >;
        }>
      >;
    }>;
  };
}

interface NavigatorWithBluetooth extends Navigator {
  bluetooth?: {
    requestDevice: (opts: Record<string, unknown>) => Promise<BtDeviceLike>;
  };
}

let cachedDevice: BtDeviceLike | null = null;

const COMMON_ESC_POS_SERVICES = [
  "000018f0-0000-1000-8000-00805f9b34fb", // standard ESC/POS BLE service
  "49535343-fe7d-4ae5-8fa9-9fafd205e455", // ISSC transparent UART
  "e7810a71-73ae-499d-8c15-faa9aef0c3f2", // generic thermal BLE
];

export function isWebBluetoothSupported(): boolean {
  return typeof navigator !== "undefined" && Boolean((navigator as NavigatorWithBluetooth).bluetooth);
}

export async function pairBluetoothPrinter(): Promise<{ name: string }> {
  const nav = navigator as NavigatorWithBluetooth;
  if (!nav.bluetooth) {
    throw new Error("Web Bluetooth is unavailable on this WebView. Use a raw TCP printer profile or Android Bluetooth SPP bridge.");
  }
  const device = await nav.bluetooth.requestDevice({
    acceptAllDevices: true,
    optionalServices: COMMON_ESC_POS_SERVICES,
  });
  cachedDevice = device;
  return { name: device.name || "Thermal Printer" };
}

export async function streamEscPosOverBluetooth(
  bytes: number[],
  chunkSize = 100,
  retries = 2
): Promise<void> {
  const data = new Uint8Array(bytes);
  let lastError: unknown = null;

  for (let attempt = 0; attempt <= retries; attempt++) {
    try {
      if (!cachedDevice) {
        await pairBluetoothPrinter();
      }
      if (!cachedDevice?.gatt) {
        throw new Error("Selected Bluetooth device does not expose GATT.");
      }

      const server = cachedDevice.gatt.connected
        ? await cachedDevice.gatt.connect()
        : await cachedDevice.gatt.connect();

      const services = await server.getPrimaryServices();
      let writable: {
        properties: { write?: boolean; writeWithoutResponse?: boolean };
        writeValue: (data: BufferSource) => Promise<void>;
        writeValueWithoutResponse?: (data: BufferSource) => Promise<void>;
      } | null = null;

      for (const svc of services) {
        const chars = await svc.getCharacteristics();
        for (const ch of chars) {
          if (ch.properties.writeWithoutResponse || ch.properties.write) {
            writable = ch;
            break;
          }
        }
        if (writable) break;
      }

      if (!writable) {
        throw new Error("No writable GATT characteristic found on printer.");
      }

      for (let i = 0; i < data.length; i += chunkSize) {
        const slice = data.slice(i, i + chunkSize);
        if (writable.properties.writeWithoutResponse && writable.writeValueWithoutResponse) {
          await writable.writeValueWithoutResponse(slice);
        } else {
          await writable.writeValue(slice);
        }
        await new Promise((r) => window.setTimeout(r, 15));
      }
      return;
    } catch (err) {
      lastError = err;
      if (attempt < retries) {
        await new Promise((r) => window.setTimeout(r, 300 * (attempt + 1)));
      }
    }
  }

  throw lastError instanceof Error
    ? lastError
    : new Error("Bluetooth ESC/POS print failed after retries.");
}
