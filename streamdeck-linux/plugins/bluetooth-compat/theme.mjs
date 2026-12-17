// Original theme field names; independent Linux default artwork is preserved.
export const defaults = Object.freeze({icon:'#4bd3b0',background:'#202d35',text:'#edf2f5'});
export const validColor = value => typeof value === 'string' && /^#[0-9a-f]{6}$/i.test(value);
const object = value => value && typeof value === 'object' && !Array.isArray(value) ? value : {};
export function palette(settings) {
  const theme = object(settings.theme);
  return Object.fromEntries(Object.entries(defaults).map(([key,value]) => [key,validColor(theme[key]) ? theme[key] : value]));
}
export function updateTheme(settings, change, reset = false) {
  const theme = {...object(settings.theme)};
  for (const key of Object.keys(defaults)) {
    if (reset) delete theme[key];
    else if (Object.hasOwn(object(change),key)) {
      if (!validColor(change[key])) throw new Error('Use six-digit hex colors, for example #4BD3B0.');
      theme[key] = change[key];
    }
  }
  return {...settings,theme};
}
export function inactiveColor(settings) {
  if (!Object.keys(defaults).some(key=>validColor(object(settings.theme)[key]))) return '#a4b3bd';
  const {icon,background}=palette(settings);
  return '#'+[1,3,5].map(i=>Math.round(parseInt(icon.slice(i,i+2),16)*.38+parseInt(background.slice(i,i+2),16)*.62).toString(16).padStart(2,'0')).join('');
}
