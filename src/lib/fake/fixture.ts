// A realistic simulated C: drive for the fixture backend.
// `r` names a rule from ./rules that matched this item; children inherit it.

export interface F {
  n: string;
  /** Size in bytes, for files. Folders are summed. */
  s?: number;
  r?: string;
  /** A protected system location (DANGER floor). Inherited. */
  p?: boolean;
  /** Only this exact item is protected; its contents are not. */
  pi?: boolean;
  /** Days since last modified. */
  m?: number;
  k?: 'link' | 'inaccessible';
  c?: F[];
}

const KB = 1024;
const MB = 1024 * KB;
const GB = 1024 * MB;

const f = (n: string, s: number, m = 30): F => ({ n, s, m });
const d = (n: string, c: F[], extra: Partial<F> = {}): F => ({ n, c, ...extra });
/** A folder whose many small files are summed into one blob. */
const blob = (n: string, s: number, m = 10, extra: Partial<F> = {}): F => ({ n, c: [{ n: '(files)', s, m }], ...extra });

function project(name: string, junk: F[], days: number): F {
  return d(name, [
    f('package.json', 2 * KB, days),
    blob('src', 40 * MB, days),
    ...junk,
  ]);
}

export function fixture(big = false): F {
  const documents = d(
    'Documents',
    [
      d('Git', [
        project('photo-app', [blob('node_modules', 612 * MB, 3, { r: 'node-modules' })], 3),
        d('game-engine', [
          f('Cargo.toml', 3 * KB, 5),
          blob('src', 18 * MB, 5),
          blob('target', 13.3 * GB, 5, { r: 'cargo-target' }),
        ]),
        project('old-portfolio', [blob('node_modules', 488 * MB, 400, { r: 'node-modules' })], 400),
        project('client-dashboard', [blob('node_modules', 355 * MB, 150, { r: 'node-modules' })], 150),
      ]),
      blob('Zoom', 2.1 * GB, 60, { r: 'zoom-recordings' }),
      d('Taxes', [f('2025 return.pdf', 4 * MB, 200), f('receipts.zip', 1.4 * GB, 210)]),
      blob('Notes', 120 * MB, 2),
    ],
    { r: 'personal-folders' },
  );
  if (big) {
    const many: F[] = [];
    for (let i = 0; i < 200_000; i++) many.push(f(`capture-${String(i).padStart(6, '0')}.raw`, 1 * MB + (i % 997) * KB, 100));
    documents.c!.push(d('Captures', many));
  }

  return d('C:\\', [
    d(
      'Windows',
      [
        blob('System32', 6.2 * GB, 20, { r: 'system32' }),
        blob('WinSxS', 9.4 * GB, 20, { r: 'winsxs' }),
        blob('Installer', 2.1 * GB, 90, { r: 'windows-installer-cache' }),
        blob('Temp', 1.3 * GB, 1, { r: 'windows-temp', p: false }),
        d('SoftwareDistribution', [blob('Download', 3.4 * GB, 12, { r: 'windows-update-download', p: false })]),
        blob('Fonts', 1.1 * GB, 300),
      ],
      { r: 'windows-dir', p: true },
    ),
    d(
      'Program Files',
      [
        blob('Adobe', 6.4 * GB, 40, { r: 'program-files' }),
        blob('NVIDIA Corporation', 2.2 * GB, 40, { r: 'program-files' }),
        blob('WindowsApps', 14.1 * GB, 10, { r: 'program-files' }),
      ],
      { p: true },
    ),
    d('Program Files (x86)', [d('Steam', [d('steamapps', [blob('common', 118 * GB, 30, { r: 'steam-library' })])])], { p: true }),
    blob('Windows.old', 21.4 * GB, 8, { r: 'windows-old' }),
    { ...f('pagefile.sys', 16 * GB, 0), r: 'pagefile' },
    { ...f('hiberfil.sys', 12.7 * GB, 0), r: 'hiberfil' },
    { n: 'System Volume Information', k: 'inaccessible', c: [], p: true },
    d('Users', [ // protected item, see pi below
      d(
        'alex',
        [
          d('AppData', [
            d('Local', [
              blob('Temp', 14.9 * GB, 0, { r: 'user-temp' }),
              d('Google', [
                d('Chrome', [
                  d(
                    'User Data',
                    [
                      d('Default', [
                        blob('Cache', 1.1 * GB, 0, { r: 'chrome-cache' }),
                        blob('Code Cache', 312 * MB, 0, { r: 'chrome-cache' }),
                        f('History', 48 * MB, 0),
                        f('Login Data', 2 * MB, 4),
                      ]),
                    ],
                    { r: 'chrome-profile' },
                  ),
                ]),
              ]),
              d('Microsoft', [d('Edge', [d('User Data', [d('Default', [blob('Cache', 553 * MB, 1, { r: 'edge-cache' })])])])]),
              blob('npm-cache', 936 * MB, 3, { r: 'npm-cache' }),
              blob('ms-playwright', 1.05 * GB, 20, { r: 'playwright-browsers' }),
              blob('D3DSCache', 412 * MB, 6, { r: 'directx-shader-cache' }),
              blob('CrashDumps', 96 * MB, 40, { r: 'user-crash-dumps' }),
              d('Spotify', [blob('Data', 2.4 * GB, 1, { r: 'spotify-cache' })]),
              d('Docker', [d('wsl', [f('docker_data.vhdx', 31.2 * GB, 2)], { r: 'docker-desktop-data' })]),
              blob('FooBar Tools', 1.8 * GB, 70),
            ]),
            d('Roaming', [d('discord', [blob('Cache', 379 * MB, 0, { r: 'discord-cache' })])]),
          ]),
          documents,
          d(
            'Downloads',
            [
              f('Win11_24H2_English_x64.iso', 5.4 * GB, 120),
              f('setup-photoeditor-3.2.exe', 312 * MB, 300),
              f('dataset.tar.gz', 2.2 * GB, 90),
              f('invoice-0423.pdf', 1.1 * MB, 20),
            ],
            { r: 'downloads' },
          ),
          d('Videos', [f('wedding-final.mkv', 12.4 * GB, 500), f('holiday-2025.mp4', 4.1 * GB, 160), blob('Clips', 3.2 * GB, 40)], { r: 'personal-folders' }),
          d('Pictures', [blob('2024', 9.8 * GB, 300), blob('2025', 7.9 * GB, 20)], { r: 'personal-folders' }),
          d('.cargo', [d('registry', [blob('src', 596 * MB, 5, { r: 'cargo-registry' }), blob('cache', 69 * MB, 5, { r: 'cargo-registry' })])]),
          d('.gradle', [blob('caches', 2.3 * GB, 200, { r: 'gradle-caches' })]),
          d('.android', [blob('avd', 8.1 * GB, 220, { r: 'android-avd' })]),
          { n: 'Application Data', k: 'link' },
        ],
        { r: 'user-profile' },
      ),
      blob('Public', 300 * MB, 300),
    ], { pi: true }),
  ], { pi: true });
}

export const DRIVE = { root: 'C:\\', label: 'Windows', totalBytes: 476 * GB, freeBytes: 64.2 * GB };
export const DATA_DRIVE = { root: 'D:\\', label: 'Data', totalBytes: 931 * GB, freeBytes: 402 * GB };
