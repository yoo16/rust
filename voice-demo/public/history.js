// サーバーの履歴（GET /api/history）を一覧にする
const $ = (id) => document.getElementById(id);
let entries = [];
let filter = 'all';

const LABEL = { transcribe: '文字起こし', say: '読み上げ' };

function render() {
    const list = $('list');
    list.innerHTML = '';
    const shown = entries.filter((e) => filter === 'all' || e.kind === filter);
    $('status').textContent = shown.length ? `${shown.length} 件` : '履歴はありません。';

    for (const e of shown) {
        const li = document.createElement('li');
        li.className = 'border border-stone-200 bg-white p-6';

        const head = document.createElement('p');
        head.className = 'flex items-center gap-4 text-xs tracking-widest text-stone-400';
        const kind = document.createElement('span');
        kind.textContent = LABEL[e.kind] ?? e.kind;
        const time = document.createElement('span');
        time.textContent = new Date(e.at * 1000).toLocaleString('ja-JP');
        head.append(kind, time);

        // 外から来た文字列は、textContent で表示する
        const text = document.createElement('p');
        text.className = 'mt-3 whitespace-pre-wrap font-serif text-lg leading-relaxed text-stone-800';
        text.textContent = e.text;
        li.append(head, text);

        const meta = document.createElement('p');
        meta.className = 'mt-2 font-mono text-xs text-stone-400';
        if (e.kind === 'say') meta.textContent = `声のID ${e.speaker}　${e.file}`;
        else meta.textContent = `言語 ${e.language ?? 'auto'}　音声 ${e.audio_secs.toFixed(2)} 秒`;
        li.append(meta);

        if (e.kind === 'say') {
            const audio = document.createElement('audio');
            audio.controls = true;
            audio.preload = 'none';
            audio.className = 'mt-4 w-full';
            audio.src = `/output/${encodeURIComponent(e.file)}`;
            li.append(audio);
        }
        list.append(li);
    }
}

async function load() {
    $('status').textContent = '読み込み中…';
    try {
        const res = await fetch('/api/history?limit=200');
        if (!res.ok) throw new Error((await res.json()).error ?? `エラー（${res.status}）`);
        entries = await res.json();
        render();
    } catch (e) {
        $('status').textContent = `履歴を取得できません: ${e.message}`;
    }
}

document.querySelectorAll('.filter').forEach((btn) =>
    btn.addEventListener('click', () => {
        filter = btn.dataset.filter;
        document.querySelectorAll('.filter').forEach((b) => {
            const on = b === btn;
            b.className = 'filter border px-4 py-2 ' + (on ? 'border-stone-800 bg-stone-800 text-white' : 'border-stone-200 text-stone-500 hover:text-stone-800');
        });
        render();
    })
);
$('reload').addEventListener('click', load);
load();
