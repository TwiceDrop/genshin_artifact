import {ref,computed,watchEffect} from 'vue';

// A preview URL is temporary. A deliberate Settings choice is remembered.
// Without either, the app opens dark (2026-11-15 developer decision).
const requested=new URLSearchParams(location.search).get('theme');
const preference=matchMedia('(prefers-color-scheme: dark)');
const systemDark=ref(preference.matches);
export const colorMode=ref(requested||localStorage.getItem('mona_color_mode')||'dark');
export const darkMode=computed(()=>colorMode.value==='dark'||colorMode.value==='auto'&&systemDark.value);
watchEffect(()=>{
 document.documentElement.dataset.colorMode=darkMode.value?'dark':'light';
 document.documentElement.classList.toggle('dark',darkMode.value);
});
preference.addEventListener('change',event=>{systemDark.value=event.matches});
export function setColorMode(mode){
 colorMode.value=mode;
 localStorage.setItem('mona_color_mode',mode);
 const url=new URL(location.href);
 url.searchParams.delete('theme');
 history.replaceState(history.state,'',url);
}

const axis={axisLine:{lineStyle:{color:'#696b80'}},axisTick:{lineStyle:{color:'#696b80'}},axisLabel:{color:'#b9bed4'},splitLine:{lineStyle:{color:'#3c3b50'}}};
export const chartTheme=computed(()=>darkMode.value?{
 backgroundColor:'transparent',textStyle:{color:'#b9bed4'},title:{textStyle:{color:'#eff0f7'},subtextStyle:{color:'#b9bed4'}},
 legend:{textStyle:{color:'#b9bed4'}},tooltip:{backgroundColor:'#242333',borderColor:'#3c3b50',textStyle:{color:'#eff0f7'}},
 categoryAxis:axis,valueAxis:axis,logAxis:axis,timeAxis:axis,
 color:['#91b3c7','#83c7a3','#dbb674','#ee8c91','#a89bd5','#81c7d0'],
 pie:{label:{color:'#b9bed4'},labelLine:{lineStyle:{color:'#696b80'}}},
}:undefined);
