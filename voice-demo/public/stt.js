const fileInput = document.getElementById('file-input');
const recordBtn = document.getElementById('record-btn');
const recordTime = document.getElementById('record-time');
const recordMessage = document.getElementById('record-message');
const player = document.getElementById('player');
const languageSelect = document.getElementById('language');
const sendBtn = document.getElementById('send-btn');
const statusEl = document.getElementById('status');

const resultSection = document.getElementById('result-section');
const resultText = document.getElementById('result-text');
const segmentsEl = document.getElementById('segments');
const copyBtn = document.getElementById('copy-btn');

// 文字起こしの対象（ファイル、または録音）
let audioBlob = null;
let audioName = '';

function setAudio(blob, name) {
    audioBlob = blob;
    audioName = name;
    if (player.src) URL.revokeObjectURL(player.src);
    player.src = URL.createObjectURL(blob);
    player.classList.remove('hidden');
    sendBtn.disabled = false;
    statusEl.innerText = `${name}（${(blob.size / 1024 / 1024).toFixed(2)} MB）`;
}

// ---- ファイル選択 ----
fileInput.addEventListener('change', () => {
    const file = fileInput.files[0];
    if (file) setAudio(file, file.name);
});

// ---- 録音 ----
let recorder = null;
let timer = null;

async function startRecording() {
    if (!navigator.mediaDevices?.getUserMedia) {
        recordMessage.innerText = 'このページでは録音できません（localhost か HTTPS で開いてください）';
        return;
    }
    let stream;
    try {
        stream = await navigator.mediaDevices.getUserMedia({ audio: true });
    } catch (e) {
        recordMessage.innerText = 'マイクを使用できません。ブラウザの許可を確認してください';
        return;
    }

    const chunks = [];
    recorder = new MediaRecorder(stream);
    recorder.ondataavailable = (e) => chunks.push(e.data);
    recorder.onstop = () => {
        stream.getTracks().forEach((t) => t.stop()); // マイクを解放
        clearInterval(timer);
        setAudio(new Blob(chunks, { type: recorder.mimeType }), '録音');
    };
    recorder.start();

    const startedAt = Date.now();
    recordTime.innerText = '00:00';
    timer = setInterval(() => {
        const s = Math.floor((Date.now() - startedAt) / 1000);
        recordTime.innerText = `${String(Math.floor(s / 60)).padStart(2, '0')}:${String(s % 60).padStart(2, '0')}`;
    }, 500);

    recordBtn.innerText = '録音停止';
    recordMessage.innerText = '録音中…';
}

function stopRecording() {
    recorder.stop();
    recordBtn.innerText = '録音開始';
    recordMessage.innerText = '';
}

recordBtn.addEventListener('click', () => {
    if (recorder && recorder.state === 'recording') {
        stopRecording();
    } else {
        startRecording();
    }
});

// ---- 文字起こし ----
const formatTime = (secs) => {
    const cs = Math.round(secs * 100);
    const total = Math.floor(cs / 100);
    const mm = String(Math.floor(total / 60)).padStart(2, '0');
    const ss = String(total % 60).padStart(2, '0');
    return `${mm}:${ss}.${String(cs % 100).padStart(2, '0')}`;
};

sendBtn.addEventListener('click', async () => {
    if (!audioBlob) return;

    sendBtn.disabled = true;
    statusEl.innerText = '文字起こし中…（順番待ちの場合は、少し時間がかかります）';

    const form = new FormData();
    form.append('file', audioBlob, audioName);

    try {
        const res = await fetch(`/api/stt/transcribe?language=${languageSelect.value}`, {
            method: 'POST',
            body: form,
        });
        const data = await res.json();
        if (!res.ok) throw new Error(data.error || `エラー（${res.status}）`);
        showResult(data);
        statusEl.innerText = '完了しました';
    } catch (e) {
        statusEl.innerText = `失敗しました: ${e.message}`;
    } finally {
        sendBtn.disabled = false;
    }
});

function showResult(data) {
    resultSection.classList.remove('hidden');
    // 外部から来た文字列は、innerText / textContent で表示する
    resultText.innerText = data.text || '（文字が検出されませんでした）';

    document.getElementById('stat-audio').innerText = `${data.audio_secs.toFixed(2)} 秒`;
    document.getElementById('stat-infer').innerText = `${data.infer_secs.toFixed(2)} 秒`;
    document.getElementById('stat-rtf').innerText = data.rtf.toFixed(3);

    segmentsEl.innerHTML = '';
    data.segments.forEach((seg) => {
        const tr = document.createElement('tr');
        const time = document.createElement('td');
        time.className = 'px-5 py-3 font-mono text-xs text-stone-500';
        time.textContent = `${formatTime(seg.start)} - ${formatTime(seg.end)}`;
        const text = document.createElement('td');
        text.className = 'px-5 py-3';
        text.textContent = seg.text;
        tr.append(time, text);
        segmentsEl.appendChild(tr);
    });
    resultSection.scrollIntoView({ behavior: 'smooth' });
}

copyBtn.addEventListener('click', async () => {
    await navigator.clipboard.writeText(resultText.innerText);
    copyBtn.innerText = 'コピーしました';
    setTimeout(() => (copyBtn.innerText = 'コピー'), 1500);
});
