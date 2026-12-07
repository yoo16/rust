// 声の一覧の取得、セリフの送信、再生を行う
const $ = (id) => document.getElementById(id);

function setStatus(msg, isError = false) {
  const el = $('status');
  el.textContent = msg;
  el.className = 'mt-4 min-h-6 text-sm ' + (isError ? 'text-red-600' : 'text-stone-500');
}

// API のエラーは { "error": "..." } の JSON
async function errorMessage(res) {
  try { return (await res.json()).error; } catch { return `エラー（${res.status}）`; }
}

async function loadSpeakers() {
  try {
    const res = await fetch('/api/tts/speakers');
    if (!res.ok) throw new Error(await errorMessage(res));
    const sel = $('speaker');
    sel.innerHTML = '';
    for (const sp of await res.json()) {
      const group = document.createElement('optgroup');
      group.label = sp.name;
      for (const st of sp.styles) {
        const opt = document.createElement('option');
        opt.value = st.id;
        opt.textContent = `${sp.name}（${st.name}）`;
        group.appendChild(opt);
      }
      sel.appendChild(group);
    }
    const saved = localStorage.getItem('speaker');
    if (saved) sel.value = saved;
  } catch (e) {
    setStatus(e.message, true);
  }
}

async function send() {
  const text = $('text').value;
  if (!text.trim()) return setStatus('セリフを入力してください', true);
  $('send').disabled = true;
  setStatus('合成中…');
  try {
    const speaker = Number($('speaker').value);
    localStorage.setItem('speaker', speaker);
    const res = await fetch('/api/tts/say', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ text, speaker }),
    });
    if (!res.ok) throw new Error(await errorMessage(res));
    const url = URL.createObjectURL(await res.blob());
    const saved = res.headers.get('X-Saved-As');
    $('player').src = url;
    $('download').href = url;
    $('download').download = saved || 'say.wav';
    $('download').classList.remove('hidden');
    $('download').classList.add('block');
    $('saved').textContent = saved ? `サーバーに保存しました: ${saved}` : '';
    await $('player').play().catch(() => {});
    setStatus('完了');
  } catch (e) {
    setStatus(e.message, true);
  } finally {
    $('send').disabled = false;
  }
}

$('send').onclick = send;
$('text').addEventListener('keydown', (e) => {
  if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) send();
});
loadSpeakers();
