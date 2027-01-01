export const REPO = 'https://github.com/GetAppCraft-Inc/wirecraft';

/** A file of the latest release; the names are set in `.github/workflows/pipeline.yml`. */
export const download = (file: string) => `${REPO}/releases/latest/download/WireCraft-${file}`;
