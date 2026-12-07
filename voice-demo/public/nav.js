// 全ページ共通のナビゲーション（body の先頭に差し込む）
const links = [
  ['index.html', 'ホーム'],
  ['stt.html', '音声認識'],
  ['tts.html', '音声合成'],
  ['talk.html', '対話'],
  ['history.html', '履歴'],
];
const here = location.pathname.split('/').pop() || 'index.html';
const nav = document.createElement('nav');
nav.className = 'border-b border-stone-200 bg-white';
nav.innerHTML = `<div class="max-w-5xl mx-auto px-6 py-4 flex items-center gap-8 text-xs tracking-widest">
  <span class="font-serif text-stone-800">voice-demo</span>
  ${links.map(([href, label]) =>
    `<a href="${href}" class="${href === here ? 'text-stone-800 border-b border-stone-800' : 'text-stone-400 hover:text-stone-800'} pb-1">${label}</a>`
  ).join('')}
</div>`;
document.body.prepend(nav);
