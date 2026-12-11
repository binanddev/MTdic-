use wasm_bindgen_futures::spawn_local;
use yew::prelude::*;

use crate::{
    api,
    i18n::{tr, trf},
};

#[derive(Properties, PartialEq)]
pub struct ColabAudioProps {
    pub busy: UseStateHandle<bool>,
    pub on_imported: Callback<()>,
    pub on_close: Callback<()>,
}

#[function_component(ColabAudio)]
pub fn colab_audio(props: &ColabAudioProps) -> Html {
    let notice = use_state(|| None::<Result<String, String>>);
    let submit = |action: &'static str, picker: &'static str| {
        let (busy, notice, on_imported) = (
            props.busy.clone(),
            notice.clone(),
            props.on_imported.clone(),
        );
        Callback::from(move |_| {
            let (busy, notice, on_imported) = (busy.clone(), notice.clone(), on_imported.clone());
            busy.set(true);
            notice.set(None);
            spawn_local(async move {
                let result = match api::choose(picker).await {
                    Ok(Some(path)) => api::audio_colab(action, path).await.map(Some),
                    Ok(None) => Ok(None),
                    Err(message) => Err(message),
                };
                let message = match result {
                    Ok(Some(count)) => {
                        let message = match (action, count) {
                            ("save_notebook", _) => tr("Đã lưu notebook Google Colab.").to_owned(),
                            ("export_missing", 0) => tr("Tất cả mục từ và câu ví dụ đều đã có âm thanh.").to_owned(),
                            ("export_missing", count) => {
                                trf("Đã xuất {} mục cần tạo âm thanh.", &[&count.to_string()])
                            }
                            (_, 0) => tr("ZIP không có âm thanh mới khớp với từ hoặc câu ví dụ còn thiếu.").to_owned(),
                            (_, count) => {
                                on_imported.emit(());
                                trf("Đã nhập {} tệp MP3 mới.", &[&count.to_string()])
                            }
                        };
                        Some(Ok(message))
                    }
                    Ok(None) => None,
                    Err(message) => Some(Err(message)),
                };
                notice.set(message);
                busy.set(false);
            });
        })
    };
    html! {
        <>
            <div class="modal-body batch-audio">
                <p>{tr("Tạo MP3 tiếng Anh cho mục từ và câu ví dụ bằng Kokoro trên Google Colab. JSON chỉ chứa văn bản cần đọc.")}</p>
                <ol class="colab-steps">
                    <li>
                        <p>{tr("Lưu tệp JSON và notebook Colab.")}</p>
                        <div class="import-pickers">
                            <button type="button" class="button secondary" disabled={*props.busy}
                                onclick={submit("export_missing", "colab_json")}>{tr("Xuất JSON còn thiếu")}</button>
                            <button type="button" class="button secondary" disabled={*props.busy}
                                onclick={submit("save_notebook", "colab_notebook")}>{tr("Lưu notebook Colab")}</button>
                        </div>
                    </li>
                    <li>
                        <p>{tr("Mở colab.research.google.com, chọn Tải lên để mở MTdic-Colab-Audio.ipynb, rồi chọn Chạy tất cả. Notebook tự cài thư viện và tải mô hình.")}</p>
                        <p>{tr("Nếu Colab chưa cấp GPU, vào Thời gian chạy → Thay đổi loại thời gian chạy, chọn GPU rồi chạy lại.")}</p>
                    </li>
                    <li>
                        <p>{tr("Chọn tệp JSON khi được hỏi. Khi chạy xong, tải MTdic-colab-audio.zip từ bảng Tệp nếu trình duyệt chưa tự tải xuống.")}</p>
                    </li>
                    <li>
                        <p>{tr("Nhập ZIP để bổ sung các bản thu còn thiếu.")}</p>
                        <button type="button" class="button secondary" disabled={*props.busy}
                            onclick={submit("import_zip", "zip")}>{tr("Nhập ZIP âm thanh")}</button>
                    </li>
                </ol>
                if *props.busy {
                    <p role="status">{tr("Đang xử lý tệp…")}</p>
                }
                if let Some(message) = notice.as_ref() {
                    {match message {
                        Ok(message) => html! { <p role="status">{message.clone()}</p> },
                        Err(message) => html! { <p class="form-error" role="alert">{message.clone()}</p> },
                    }}
                }
            </div>
            <div class="modal-actions">
                <button type="button" class="button secondary" disabled={*props.busy}
                    onclick={props.on_close.reform(|_| ())}>{tr("Đóng")}</button>
            </div>
        </>
    }
}
