import React from 'react';

export const avatarChoices = ['spark','compass','eye','code','shield','pen','clock','chart'] as const;
const colors:Record<string,string> = {red:'#a91e2c',blue:'#245ca6',green:'#176847',purple:'#6940a0',amber:'#915008'};
const glyphs:Record<string,React.ReactNode> = {
 spark:<><path d="M24 7 28 20 41 24 28 28 24 41 20 28 7 24 20 20Z"/><path d="m15 15 3 3m12 12 3 3m0-18-3 3M18 30l-3 3"/></>,
 compass:<><circle cx="24" cy="24" r="16"/><path d="m29 12-4 13-13 11 5-13Z"/><circle cx="24" cy="24" r="2"/></>,
 eye:<><path d="M6 24Q24 5 42 24 24 43 6 24Z"/><circle cx="24" cy="24" r="7"/><path d="M24 9v4m0 22v4"/></>,
 code:<><path d="m17 13-11 11 11 11m14-22 11 11-11 11M27 10l-6 28"/></>,
 shield:<><path d="M24 7 39 13v11q-2 11-15 17Q11 35 9 24V13Z"/><path d="m16 24 6 6 11-13"/></>,
 pen:<><path d="m11 35 4-13L31 6l11 11-16 16Z"/><path d="m15 22 11 11m0-22 11 11M7 41h34"/></>,
 clock:<><circle cx="24" cy="24" r="16"/><path d="M24 12v12l9 5M24 5v3m0 32v3M5 24h3m32 0h3"/></>,
 chart:<><path d="M8 40h32M12 35V23h6v12m3 0V15h6v20m3 0V8h6v27"/><path d="m9 17 8-7 5 2"/></>,
};
export default function AsuraAvatar({avatar,color,size=42}:{avatar?:string;color?:string;size?:number}) {
 return <svg role="img" aria-label={(avatar||'spark')+' avatar'} width={size} height={size} viewBox="0 0 48 48">
  <rect width="48" height="48" rx="11" fill={colors[color||'red']||colors.red}/>
  <g fill="none" stroke="#fff" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round">{glyphs[avatar||'spark']||glyphs.spark}</g>
 </svg>;
}
