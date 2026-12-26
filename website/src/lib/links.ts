const repo = 'https://github.com/mindlet-org/chjave';

export const version = '0.6.0';

export const links = {
  repo,
  download: `${repo}/releases/download/v${version}/Chjave-${version}.dmg`,
  release: `${repo}/releases/latest`,
  docs: `${repo}#documentation`,
  securityModel: `${repo}/blob/main/docs/security.md`,
  report: `${repo}/blob/main/SECURITY.md`,
  changelog: `${repo}/blob/main/CHANGELOG.md`,
  contributing: `${repo}/blob/main/CONTRIBUTING.md`,
  license: `${repo}/blob/main/LICENSE`,
  mindlet: 'https://mindlet.org',
  cli: 'cargo install --git https://github.com/mindlet-org/chjave chjave-cli',
};
