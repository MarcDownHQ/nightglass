const agent = typeof navigator === 'undefined' ? '' : navigator.userAgent;
export const ANDROID = agent.includes('Android');
export const IOS = /iPhone|iPad|iPod/.test(agent) || (agent.includes('Macintosh') && navigator.maxTouchPoints > 1);
export const MOBILE = ANDROID || IOS;
