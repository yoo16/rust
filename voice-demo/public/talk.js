// 録音 → 文字起こし → 読み上げ を順番に行う。サーバーの API は既存の2つだけ使う
const $ = (id) => document.getElementById(id);
const recordBtn = $('record-btn');
const statusEl = $('status');

// ---- 共通 ----
const setStatus = (msg, isError = false) => {
    statusEl.textContent = msg;
    statusEl.className = 'mt-4 min-h-6 text-sm ' + (isError ? 'text-red-600' : 'text-stone-500');
};

/** 進み具合の表示。done は完了、active は実行中、それ以外は未着手 */
function setStep(name, state) {
    const cls = { done: 'text-stone-500', active: 'text-white bg-stone-800', idle: 'text-stone-300' };
    const el = $(`step-${name}`);
    el.className = `py-3 ${state === 'active' ? cls.active : 'bg-white ' + cls[state]}`;
}
const resetSteps = () => ['rec', 'stt', 'tts'].forEach((s) => setStep(s, 'idle'));

// API のエラーは { "error": "..." } の JSON
async function errorMessage(res) {
    try { return (await res.json()).error; } catch { return `エラー（${res.status}）`; }
}

// ---- 声の一覧 ----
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
        const saved = localStorage.getItem('speaker'); // 音声合成のページと共有
        if (saved) sel.value = saved;
    } catch (e) {
        setStatus(`声の一覧を取得できません: ${e.message}`, true);
    }
}
$('speaker').addEventListener('change', (e) => localStorage.setItem('speaker', e.target.value));

// ---- API ----
async function transcribe(blob) {
    const form = new FormData();
    form.append('file', blob, 'recording');
    const res = await fetch(`/api/stt/transcribe?language=${$('language').value}`, { method: 'POST', body: form });
    if (!res.ok) throw new Error(await errorMessage(res));
    return (await res.json()).text.trim();
}

async function say(text) {
    const res = await fetch('/api/tts/say', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ text, speaker: Number($('speaker').value) }),
    });
    if (!res.ok) throw new Error(await errorMessage(res));
    return URL.createObjectURL(await res.blob());
}

// ---- やりとりの表示 ----
/** 1 回分のやりとりを一覧の先頭に足す。返すオブジェクトで、読み上げの結果を差し替える */
function addTurn(text) {
    $('empty').classList.add('hidden');
    const li = document.createElement('li');
    li.className = 'border border-stone-200 bg-white p-6';
    li.innerHTML = `
        <p class="text-xs tracking-widest text-stone-400">YOU → VOICE</p>
        <textarea rows="2" class="mt-3 w-full border border-stone-200 px-3 py-2 font-serif text-lg leading-relaxed text-stone-800 focus:outline-none focus:border-stone-500"></textarea>
        <div class="mt-3 flex flex-wrap items-center gap-4">
            <button class="redo bg-stone-800 px-5 py-2 text-xs tracking-widest text-white hover:bg-stone-600 disabled:bg-stone-300">読み上げ直す</button>
            <a class="download hidden text-xs tracking-widest text-stone-400 hover:text-stone-800">WAV を保存</a>
        </div>
        <audio controls class="mt-4 w-full"></audio>`;
    const area = li.querySelector('textarea');
    area.value = text; // 外から来た文字列は value / textContent で入れる
    $('log').prepend(li);

    const audio = li.querySelector('audio');
    const download = li.querySelector('.download');
    const redo = li.querySelector('.redo');

    const speak = async () => {
        const t = area.value.trim();
        if (!t) return setStatus('文が空です', true);
        redo.disabled = true;
        setStep('tts', 'active');
        setStatus('読み上げを作っています…');
        try {
            const url = await say(t);
            audio.src = url;
            download.href = url;
            download.download = 'talk.wav';
            download.classList.remove('hidden');
            setStep('tts', 'done');
            setStatus('完了しました');
            await audio.play().catch(() => {}); // 自動再生を止められても、プレーヤーで再生できる
        } catch (e) {
            setStep('tts', 'idle');
            setStatus(`読み上げに失敗しました: ${e.message}`, true);
        } finally {
            redo.disabled = false;
        }
    };
    redo.addEventListener('click', speak);
    return { speak };
}

// ---- 録音 ----
let recorder = null;
let timer = null;

async function startRecording() {
    if (!navigator.mediaDevices?.getUserMedia) {
        return setStatus('このページでは録音できません（localhost か HTTPS で開いてください）', true);
    }
    let stream;
    try {
        stream = await navigator.mediaDevices.getUserMedia({ audio: true });
    } catch {
        return setStatus('マイクを使用できません。ブラウザの許可を確認してください', true);
    }

    const chunks = [];
    recorder = new MediaRecorder(stream);
    recorder.ondataavailable = (e) => chunks.push(e.data);
    recorder.onstop = () => {
        stream.getTracks().forEach((t) => t.stop()); // マイクを解放
        clearInterval(timer);
        $('record-time').textContent = '';
        recordBtn.textContent = '録音開始';
        handleRecording(new Blob(chunks, { type: recorder.mimeType }));
    };
    recorder.start();

    resetSteps();
    setStep('rec', 'active');
    setStatus('録音中です。話し終えたら、もう一度ボタンを押してください');
    recordBtn.textContent = '録音停止';
    const started = Date.now();
    timer = setInterval(() => {
        const s = Math.floor((Date.now() - started) / 1000);
        $('record-time').textContent = `${String(Math.floor(s / 60)).padStart(2, '0')}:${String(s % 60).padStart(2, '0')}`;
    }, 250);
}

/** 録音のあとの流れ: 文字起こし → 読み上げ */
async function handleRecording(blob) {
    recordBtn.disabled = true;
    setStep('rec', 'done');
    setStep('stt', 'active');
    setStatus('文字起こし中…（順番待ちの場合は、少し時間がかかります）');
    try {
        const text = await transcribe(blob);
        if (!text) {
            setStep('stt', 'idle');
            return setStatus('文字が検出されませんでした。もう一度話してみてください', true);
        }
        setStep('stt', 'done');
        await addTurn(text).speak();
    } catch (e) {
        setStep('stt', 'idle');
        setStatus(`文字起こしに失敗しました: ${e.message}`, true);
    } finally {
        recordBtn.disabled = false;
    }
}

recordBtn.addEventListener('click', () => {
    if (recorder && recorder.state === 'recording') recorder.stop();
    else startRecording();
});

resetSteps();
loadSpeakers();
