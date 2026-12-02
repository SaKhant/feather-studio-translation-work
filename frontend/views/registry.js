/** Route metadata kept outside the legacy shell so views can be extracted one
 * at a time without changing navigation or the persisted workspace contract. */
const PAGE_TITLES = Object.freeze({
  settings: 'Settings',
  import: 'Import & Alignment',
  export: 'Export',
  backup: 'Backup & Restore',
  glossary: 'Glossary Terms',
  teams: 'Teams',
  assignments: 'Assignments',
  reports: 'Reports',
  announcements: 'Announcements',
  office: 'Office'
});

export function createViewRegistry() {
  return Object.freeze({
    titleFor: page => PAGE_TITLES[page] || 'Feather',
    has: page => page === 'projects' || page === 'chapters' || page === 'editor' || page in PAGE_TITLES,
    pages: () => Object.keys(PAGE_TITLES)
  });
}
