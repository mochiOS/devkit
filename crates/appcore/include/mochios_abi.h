#ifndef MOCHIOS_ABI_H
#define MOCHIOS_ABI_H

#include <stddef.h>
#include <stdint.h>

/// ABIバージョンの上位16ビットに格納するメジャー番号です。
///
/// @since 27.0-dp.1
#define MOCHIOS_ABI_VERSION_MAJOR 1u
/// ABIバージョンのビット8から15に格納するマイナー番号です。
///
/// @since 27.0-dp.1
#define MOCHIOS_ABI_VERSION_MINOR 1u
/// ABIバージョンの下位8ビットに格納するパッチ番号です。
///
/// @since 27.0-dp.1
#define MOCHIOS_ABI_VERSION_PATCH 0u
/// ヘッダーが対象とするABIの番号です。
///
/// 実行時の値は`mochios_abi_version`で取得します。
///
/// @since 27.0-dp.1
#define MOCHIOS_ABI_VERSION ((MOCHIOS_ABI_VERSION_MAJOR << 16) | (MOCHIOS_ABI_VERSION_MINOR << 8) | MOCHIOS_ABI_VERSION_PATCH)

/// 要求の処理に成功しました。
///
/// 任意の結果が存在するかは別途確認します。
///
/// @since 27.0-dp.1
#define MOCHIOS_STATUS_OK 0
/// 必須のポインタまたは長さが正の入力文字列の先頭が`NULL`です。
///
/// @since 27.0-dp.1
#define MOCHIOS_STATUS_NULL_POINTER 1
/// 入力または読み取ったデータをUTF-8として解釈できません。
///
/// @since 27.0-dp.1
#define MOCHIOS_STATUS_INVALID_UTF8 2
/// 識別子、添字、役割の組み合わせなどが許容範囲外です。
///
/// @since 27.0-dp.1
#define MOCHIOS_STATUS_INVALID_ARGUMENT 3
/// 出力容量が不足しています。
///
/// 通知された必要バイト数を確保して再試行してください。
///
/// @since 27.0-dp.1
#define MOCHIOS_STATUS_BUFFER_TOO_SMALL 4
/// 現在の環境またはビルド構成では要求した処理を利用できません。
///
/// @since 27.0-dp.1
#define MOCHIOS_STATUS_UNSUPPORTED_PLATFORM 5
/// システム要求やファイル処理に失敗しました。
///
/// `mochios_last_system_error`で詳細なコードを取得します。
///
/// @since 27.0-dp.1
#define MOCHIOS_STATUS_SYSTEM_ERROR 6
/// Rust側でパニックを捕捉しました。
///
/// 処理途中の変更が取り消される保証はありません。
///
/// @since 27.0-dp.1
#define MOCHIOS_STATUS_PANIC 255

/// 書類の閲覧に使用するアプリケーションを指定するビットです。
///
/// @since 27.0-dp.1
#define MOCHIOS_ASSOCIATION_ROLE_VIEW ((uint16_t)1u << 0)
/// 書類の編集に使用するアプリケーションを指定するビットです。
///
/// @since 27.0-dp.1
#define MOCHIOS_ASSOCIATION_ROLE_EDIT ((uint16_t)1u << 1)
/// 閲覧と編集の両方を対象にする役割マスクです。
///
/// @since 27.0-dp.1
#define MOCHIOS_ASSOCIATION_ROLE_ALL (MOCHIOS_ASSOCIATION_ROLE_VIEW | MOCHIOS_ASSOCIATION_ROLE_EDIT)

/// UTF-8文字列を借用する範囲です。
///
/// 入力では呼び出し中に領域を有効に保ちます。終端のゼロは不要です。
///
/// @since 27.0-dp.1
typedef struct MochiosStringView {
    /// 読み取り可能な先頭アドレスです。空文字列では`NULL`を指定できます。
    ///
    /// @since 27.0-dp.1
    const uint8_t *data;
    /// `data`から読み取るバイト数です。文字数ではありません。
    ///
    /// @since 27.0-dp.1
    uint64_t length;
} MochiosStringView;

/// 呼び出し元が所有する書き込み領域です。
///
/// 出力には終端のゼロを追加しません。
///
/// @since 27.0-dp.1
typedef struct MochiosMutableBuffer {
    /// 書き込み先の先頭です。容量照会では容量を0にして`NULL`を指定できます。
    ///
    /// @since 27.0-dp.1
    uint8_t *data;
    /// `data`に書き込める最大バイト数です。
    ///
    /// @since 27.0-dp.1
    uint64_t capacity;
} MochiosMutableBuffer;

/// 公開前のコントロールセンターのカードに見出しと行を蓄える不透明型です。
///
/// @since 27.0-dp.1
typedef struct MochiosControlCenterItem MochiosControlCenterItem;
/// エラー表示用のウィンドウを追跡する不透明型です。
///
/// @since 27.0-dp.1
typedef struct MochiosAlert MochiosAlert;
/// 開く書類の選択結果とキャンセルを保持する不透明型です。
///
/// @since 27.0-dp.1
typedef struct MochiosOpenPanel MochiosOpenPanel;
/// 保存先の候補とユーザーが選択したパスを管理する不透明型です。
///
/// @since 27.0-dp.1
typedef struct MochiosSavePanel MochiosSavePanel;
/// 識別子ごとに復旧用ファイルを管理するディレクトリを表す不透明型です。
///
/// @since 27.0-dp.1
typedef struct MochiosRecoveryStore MochiosRecoveryStore;
/// 読み込んだ復旧用データと元の書類の情報を所有する不透明型です。
///
/// @since 27.0-dp.1
typedef struct MochiosRecoveryRecord MochiosRecoveryRecord;
/// 復旧用ファイルの識別子を列挙時点の順序で保持する不透明型です。
///
/// @since 27.0-dp.1
typedef struct MochiosRecoveryIdentifiers MochiosRecoveryIdentifiers;
/// ウィンドウの復元情報を保存するファイルを指定する不透明型です。
///
/// @since 27.0-dp.1
typedef struct MochiosSessionStore MochiosSessionStore;
/// 復元対象のウィンドウと書類の情報を順番に保持する不透明型です。
///
/// @since 27.0-dp.1
typedef struct MochiosApplicationSession MochiosApplicationSession;
/// 取り消しとやり直しの履歴および実行待ちの操作番号を管理する不透明型です。
///
/// @since 27.0-dp.1
typedef struct MochiosUndoManager MochiosUndoManager;
/// 書類の保存済みリビジョンと現在のリビジョンを比較し、操作要求を蓄える不透明型です。
///
/// @since 27.0-dp.1
typedef struct MochiosDocumentController MochiosDocumentController;
/// 書類を扱えるアプリケーションの検索結果を所有する不透明型です。
///
/// @since 27.0-dp.1
typedef struct MochiosAssociationHandlers MochiosAssociationHandlers;
/// クリップボードへの反映前にコンテンツタイプとバイト列を蓄える不透明型です。
///
/// @since 27.0-dp.1
typedef struct MochiosClipboardWrite MochiosClipboardWrite;
/// クリップボードから読み取った時点のコンテンツタイプとバイト列を所有する不透明型です。
///
/// @since 27.0-dp.1
typedef struct MochiosClipboardContent MochiosClipboardContent;

#ifdef __cplusplus
extern "C" {
#endif

/* Background tasks: create/query/release on the same UI thread. No Kome
 * closure is ever invoked or released on a worker. IDs are never reused. */
/// 実行待ちキューが満杯のため、新しいタスクを受け付けられません。
///
/// @since 27.0-dp.1-shared.1
#define MOCHIOS_TASK_QUEUE_FULL 1001
/// スコープ数、タスク数、結果の予約容量またはUI通知の登録数が上限に達しました。
///
/// @since 27.0-dp.1-shared.1
#define MOCHIOS_TASK_RESOURCE_LIMIT 1002
/// 現在のUIスレッドでIDが無効か、要求した種類の結果がまだありません。
///
/// @since 27.0-dp.1-shared.1
#define MOCHIOS_TASK_INVALID_HANDLE 1003
/// 実行器の準備やIDの割り当てなどに失敗し、タスクを開始できません。
///
/// @since 27.0-dp.1-shared.1
#define MOCHIOS_TASK_UNAVAILABLE 1004
/* code has signature void(environment, task_id), retain/release take the
 * address of this descriptor. Retain must keep the descriptor itself alive. */
/// UIスレッドで完了を通知するための記述子です。
///
/// Komeのクロージャの呼び出しと解放はワーカーでは実行しません。
///
/// @since 27.0-dp.1-shared.1
typedef struct MochiosTaskCompletion {
    /// `void (*)(uint64_t environment, uint64_t task_id)`型のC関数のアドレスです。0は指定できません。
    ///
    /// @since 27.0-dp.1-shared.1
    uint64_t code;
    /// 完了時に`code`の第1引数にそのまま渡す値です。
    ///
    /// @since 27.0-dp.1-shared.1
    uint64_t environment;
    /// 記述子自身のアドレスを受け取り、対応する解放まで記述子と環境を有効に保つ必須の関数です。
    ///
    /// @since 27.0-dp.1-shared.1
    void (*retain)(uint64_t descriptor);
    /// 記述子自身のアドレスを受け取り、`retain`による保持を解除する必須の関数です。
    ///
    /// @since 27.0-dp.1-shared.1
    void (*release)(uint64_t descriptor);
} MochiosTaskCompletion;
/* Zero ID on failure; last_status is synchronous and thread-local. */
/// UI通知を登録し、同時に破棄できるタスクのスコープを作成します。
///
/// 同期処理の状態は`mochios_task_last_status`で確認します。
///
/// ## Returns
///
/// 再利用しないスコープIDです。
///
/// スレッドごとに64個まで作成でき、上限超過や初期化失敗では0を返します。
///
/// ## Errors
///
/// * `MOCHIOS_TASK_RESOURCE_LIMIT` スコープ数またはUI通知の上限に達しました。
/// * `MOCHIOS_TASK_UNAVAILABLE` 実行器またはIDを確保できません。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Ownership
///
/// 不要になったら`mochios_task_scope_destroy`で破棄します。
///
/// ## Thread Safety
///
/// 作成と操作、解放は同じUIスレッドで実行してください。
///
/// @since 27.0-dp.1-shared.1
uint64_t mochios_task_scope_create(void);
/// 所属するタスクの中止を要求し、結果とIDを無効にして以後の通知を止めます。
///
/// 同期処理の状態は`mochios_task_last_status`で確認します。
///
/// ## Parameters
///
/// * `scope` 作成元のスレッドで有効なスコープIDです。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_TASK_INVALID_HANDLE` このスレッドでIDが無効です。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Thread Safety
///
/// 作成と操作、解放は同じUIスレッドで実行してください。
///
/// @since 27.0-dp.1-shared.1
int32_t mochios_task_scope_destroy(uint64_t scope);
/// タスクAPIの同期処理の成否を調べます。
///
/// ## Returns
///
/// このスレッドで最後に記録した受付または照会の状態コードです。
///
/// 非同期処理の成否は`mochios_task_result_status`で調べます。
///
/// ## Thread Safety
///
/// 作成と操作、解放は同じUIスレッドで実行してください。
///
/// @since 27.0-dp.1-shared.1
int32_t mochios_task_last_status(void);
/* A regular UTF-8 file, at most max_bytes (1..16MiB), read under existing
 * permissions. 64MiB of maximum result space may be reserved per UI thread. */
/// 現在の権限で通常ファイルを非同期に読み、結果をUIスレッドに配送してから完了を通知します。
///
/// 読み取り失敗、上限超過、不正なUTF-8は処理エラーになります。同期処理の状態は`mochios_task_last_status`で確認します。
///
/// ## Parameters
///
/// * `scope` 作成元のスレッドで有効なスコープIDです。
/// * `path` 通常ファイルへのパスです。
/// * `length` `path`から読み取るバイト数（1～4096）です。
/// * `max_bytes` 読み取り上限（1バイト～16 MiB）です。
/// * `completion` 完了時に呼び出す関数と環境を保持する記述子です。
///
/// ## Returns
///
/// 受け付けたタスクの再利用しないIDです。
///
/// 受付失敗時は0です。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` パスまたは完了記述子が`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_ARGUMENT` 長さまたは読み取り上限が範囲外か、関数アドレスが0です。
/// * `MOCHIOS_STATUS_INVALID_UTF8` パスがUTF-8ではありません。
/// * `MOCHIOS_TASK_QUEUE_FULL` 実行待ちキューに空きがありません。
/// * `MOCHIOS_TASK_INVALID_HANDLE` このスレッドでIDが無効です。
/// * `MOCHIOS_TASK_RESOURCE_LIMIT` タスク数が1024件に達したか、予約量の合計が64 MiBを超えるか、スコープの上限に達しました。
/// * `MOCHIOS_TASK_UNAVAILABLE` 実行器またはIDを確保できません。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// パスを指定長だけ読み取れるようにし、記述子のすべての関数に有効なC関数を指定してください。
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// パスはコピーします。
///
/// `retain`から`release`まで記述子と環境を維持してください。受付失敗でも保持後に解放される場合があります。成功後は`mochios_task_release`またはスコープの破棄で結果を解放します。入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 作成と操作、解放は同じUIスレッドで実行してください。
///
/// @since 27.0-dp.1-shared.1
uint64_t mochios_task_read_text_utf8(uint64_t scope, const uint8_t *path,
    size_t length, size_t max_bytes, const MochiosTaskCompletion *completion);
/* queued=0, running=1, cancellation_requested=2, succeeded=3, failed=4,
 * cancelled=5, worker_stopped=6, invalid=7. This is not callback delivery. */
/// 完了通知の配送とは独立した実行状態を調べます。
///
/// 同期処理の状態は`mochios_task_last_status`で確認します。
///
/// ## Parameters
///
/// * `task` 照会または操作するタスクIDです。
///
/// ## Returns
///
/// 待機は0、実行中は1、中止要求済みは2、成功は3、失敗は4、中止は5、ワーカー停止は6、無効なIDなどの照会失敗は7です。
///
/// ## Errors
///
/// * `MOCHIOS_TASK_INVALID_HANDLE` このスレッドでIDが無効です。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Thread Safety
///
/// 作成と操作、解放は同じUIスレッドで実行してください。
///
/// @since 27.0-dp.1-shared.1
uint32_t mochios_task_status(uint64_t task);
/* 1 means a request was accepted, not that I/O stopped. */
/// 待機中または実行中のタスクに中止を要求します。
///
/// 同期処理の状態は`mochios_task_last_status`で確認します。
///
/// ## Parameters
///
/// * `task` 照会または操作するタスクIDです。
///
/// ## Returns
///
/// 初回の中止要求を受け付けた場合は1、それ以外は0です。
///
/// 入出力の停止は保証しません。
///
/// ## Errors
///
/// * `MOCHIOS_TASK_INVALID_HANDLE` このスレッドでIDが無効です。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Thread Safety
///
/// 作成と操作、解放は同じUIスレッドで実行してください。
///
/// @since 27.0-dp.1-shared.1
uint8_t mochios_task_cancel(uint64_t task);
/* success=0, operation_error=1, cancelled=2, stopped=3, pending=4, invalid=5. */
/// UIスレッドに届いた結果の種類を調べます。
///
/// 同期処理の状態は`mochios_task_last_status`で確認します。
///
/// ## Parameters
///
/// * `task` 照会または操作するタスクIDです。
///
/// ## Returns
///
/// 成功は0、処理エラーは1、中止は2、ワーカー停止は3、配送待ちは4、照会失敗は5です。
///
/// ## Errors
///
/// * `MOCHIOS_TASK_INVALID_HANDLE` このスレッドでIDが無効です。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Thread Safety
///
/// 作成と操作、解放は同じUIスレッドで実行してください。
///
/// @since 27.0-dp.1-shared.1
uint32_t mochios_task_result_status(uint64_t task);
/* Borrowed UTF-8 spans, UI-only, valid until release or scope destruction.
 * Copy before releasing the task. These results never use last-result TLS. */
/// 読み取りに成功した本文をUTF-8で借用します。
///
/// 同期処理の状態は`mochios_task_last_status`で確認します。
///
/// ## Parameters
///
/// * `task` 照会または操作するタスクIDです。
///
/// ## Returns
///
/// `mochios_task_text_length`バイトの先頭です。
///
/// 対象の結果がなければ`NULL`です。
///
/// ## Errors
///
/// * `MOCHIOS_TASK_INVALID_HANDLE` このスレッドでIDが無効です。要求した種類の結果が未配送の場合も該当します。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Ownership
///
/// タスクの解放またはスコープの破棄まで有効です。
///
/// 通常の文字列結果とは独立しており、必要な場合は解放前にコピーします。
///
/// ## Thread Safety
///
/// 作成と操作、解放は同じUIスレッドで実行してください。
///
/// @since 27.0-dp.1-shared.1
const uint8_t *mochios_task_text_data(uint64_t task);
/// 読み取りに成功した本文の長さを調べます。
///
/// 同期処理の状態は`mochios_task_last_status`で確認します。
///
/// ## Parameters
///
/// * `task` 照会または操作するタスクIDです。
///
/// ## Returns
///
/// UTF-8のバイト数です。
///
/// 結果がなければ0で、空文字列とは`mochios_task_last_status`で区別します。
///
/// ## Errors
///
/// * `MOCHIOS_TASK_INVALID_HANDLE` このスレッドでIDが無効です。要求した種類の結果が未配送の場合も該当します。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Thread Safety
///
/// 作成と操作、解放は同じUIスレッドで実行してください。
///
/// @since 27.0-dp.1-shared.1
size_t mochios_task_text_length(uint64_t task);
/// 処理失敗、中止または停止の説明をUTF-8で借用します。
///
/// 同期処理の状態は`mochios_task_last_status`で確認します。
///
/// ## Parameters
///
/// * `task` 照会または操作するタスクIDです。
///
/// ## Returns
///
/// `mochios_task_error_length`バイトの先頭です。
///
/// 対象の結果がなければ`NULL`です。
///
/// ## Errors
///
/// * `MOCHIOS_TASK_INVALID_HANDLE` このスレッドでIDが無効です。要求した種類の結果が未配送の場合も該当します。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Ownership
///
/// タスクの解放またはスコープの破棄まで有効です。
///
/// 通常の文字列結果とは独立しており、必要な場合は解放前にコピーします。
///
/// ## Thread Safety
///
/// 作成と操作、解放は同じUIスレッドで実行してください。
///
/// @since 27.0-dp.1-shared.1
const uint8_t *mochios_task_error_data(uint64_t task);
/// 処理失敗、中止または停止の説明の長さを調べます。
///
/// 同期処理の状態は`mochios_task_last_status`で確認します。
///
/// ## Parameters
///
/// * `task` 照会または操作するタスクIDです。
///
/// ## Returns
///
/// UTF-8のバイト数です。
///
/// 結果がなければ0で、空文字列とは`mochios_task_last_status`で区別します。
///
/// ## Errors
///
/// * `MOCHIOS_TASK_INVALID_HANDLE` このスレッドでIDが無効です。要求した種類の結果が未配送の場合も該当します。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Thread Safety
///
/// 作成と操作、解放は同じUIスレッドで実行してください。
///
/// @since 27.0-dp.1-shared.1
size_t mochios_task_error_length(uint64_t task);
/* Cancels and releases this ID, suppressing future callbacks, without joining. */
/// 中止を要求し、IDと結果を解放して以後の完了通知を止めます。
///
/// ワーカーの終了は待ちません。同期処理の状態は`mochios_task_last_status`で確認します。
///
/// ## Parameters
///
/// * `task` 照会または操作するタスクIDです。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_TASK_INVALID_HANDLE` このスレッドでIDが無効です。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Thread Safety
///
/// 作成と操作、解放は同じUIスレッドで実行してください。
///
/// @since 27.0-dp.1-shared.1
int32_t mochios_task_release(uint64_t task);

/// 実行中のAppCoreが提供するABIの番号を取得します。
///
/// ## Returns
///
/// `MOCHIOS_ABI_VERSION`と同じ形式で符号化した値です。
///
/// @since 27.0-dp.1
uint32_t mochios_abi_version(void);
/// システムエラーを記録した処理の詳細を調べます。
///
/// ## Returns
///
/// 記録されたコードです。
///
/// 入出力エラーにOSのコードがなければ-1です。通常の状態コードを返す処理は開始時に0に戻しますが、すべての関数が更新するわけではありません。
///
/// ## Thread Safety
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int64_t mochios_last_system_error(void);
/// 通常のAPIが記録した状態を調べます。
///
/// ## Returns
///
/// 最後に記録された状態コードです。
///
/// 初期値は0です。単純な照会や破棄では更新されない場合があります。タスクには`mochios_task_last_status`を使います。
///
/// ## Thread Safety
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_last_status(void);
/// 通常の状態コードとタスク用コードを診断用の名前に変換します。
///
/// ## Parameters
///
/// * `status` 名前を調べる状態コードです。
///
/// ## Returns
///
/// 静的な文字列の借用です。
///
/// 未定義の値には`unknown_status`を返します。解放しないでください。
///
/// @since 27.0-dp.1
MochiosStringView mochios_status_name(int32_t status);
/// 任意の結果について、空文字列や値0と結果なしを区別します。
///
/// ## Returns
///
/// 存在フラグを最後に更新した処理で値があれば1、なければ0です。
///
/// 整数の設定だけでは更新されません。
///
/// ## Thread Safety
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
uint8_t mochios_last_result_has_value(void);
/// 直近に記録されたUTF-8文字列を借用します。
///
/// ## Returns
///
/// 終端を保証しない先頭ポインタです。
///
/// `mochios_last_result_string_length`の範囲だけを読み、次の文字列更新またはスレッド終了までにコピーしてください。解放は禁止です。
///
/// ## Thread Safety
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
const uint8_t *mochios_last_result_string_data(void);
/// 借用した結果文字列の読み取り範囲を調べます。
///
/// ## Returns
///
/// UTF-8のバイト数です。
///
/// 空文字列と結果なしの区別には`mochios_last_result_has_value`を使います。
///
/// ## Thread Safety
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
size_t mochios_last_result_string_length(void);
/// 処理が記録した識別子や判定結果を取得します。
///
/// ## Returns
///
/// 最後に設定された符号なし整数です。
///
/// 更新しない関数を呼んでも以前の値が残ります。
///
/// ## Thread Safety
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
uint64_t mochios_last_result_u64(void);

/// クリップボードの内容を指定したUTF-8テキストで置き換えます。
///
/// ## Parameters
///
/// * `text` 書き込むテキストです。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタまたは長さが正の文字列の先頭が`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_UTF8` 文字列として扱うデータがUTF-8ではありません。
/// * `MOCHIOS_STATUS_UNSUPPORTED_PLATFORM` 実行環境がこのサービスに対応していません。
/// * `MOCHIOS_STATUS_SYSTEM_ERROR` サービスへの要求に失敗しました。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// 入力文字列は指定バイト数を呼び出し中に読み取れるUTF-8とし、長さが0のときだけ`NULL`を指定できます。
///
/// ## Ownership
///
/// 入力文字列の領域は呼び出し後に保持しません。
///
/// ## Thread Safety
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_clipboard_set_text(MochiosStringView text);
/// クリップボードの内容を指定したUTF-8テキストで置き換えます。
///
/// ## Parameters
///
/// * `data` 書き込むテキストです。
/// * `length` `data`から読み取るバイト数です。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタまたは長さが正の文字列の先頭が`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_UTF8` 文字列として扱うデータがUTF-8ではありません。
/// * `MOCHIOS_STATUS_UNSUPPORTED_PLATFORM` 実行環境がこのサービスに対応していません。
/// * `MOCHIOS_STATUS_SYSTEM_ERROR` サービスへの要求に失敗しました。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// 入力文字列は指定バイト数を呼び出し中に読み取れるUTF-8とし、長さが0のときだけ`NULL`を指定できます。
///
/// ## Ownership
///
/// 入力文字列の領域は呼び出し後に保持しません。
///
/// ## Thread Safety
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_clipboard_set_text_utf8(const uint8_t *data, size_t length);
/// クリップボードのテキストを文字列結果に読み込みます。
///
/// テキストがなければ値なしで成功します。成功後に`mochios_last_result_has_value`で有無を確認し、`mochios_last_result_string_data`と`mochios_last_result_string_length`で読み取ります。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_INVALID_UTF8` 文字列として扱うデータがUTF-8ではありません。
/// * `MOCHIOS_STATUS_UNSUPPORTED_PLATFORM` 実行環境がこのサービスに対応していません。
/// * `MOCHIOS_STATUS_SYSTEM_ERROR` サービスへの要求に失敗しました。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Thread Safety
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_clipboard_read_text_utf8(void);
/// クリップボードのテキストを呼び出し元のバッファにコピーします。
///
/// テキストがない場合の必要量は0です。
///
/// ## Parameters
///
/// * `output` 終端のゼロを含めず書き込む領域です。
/// * `required_length` 容量不足でも必要バイト数を受け取る出力先です。
/// * `has_text` テキストがあれば1、なければ0を受け取る出力先です。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタまたは長さが正の文字列の先頭が`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_UTF8` 文字列として扱うデータがUTF-8ではありません。
/// * `MOCHIOS_STATUS_BUFFER_TOO_SMALL` 容量が不足しています。必要量を通知し、バッファには書き込みません。
/// * `MOCHIOS_STATUS_UNSUPPORTED_PLATFORM` 実行環境がこのサービスに対応していません。
/// * `MOCHIOS_STATUS_SYSTEM_ERROR` サービスへの要求に失敗しました。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// 入力文字列は指定バイト数を呼び出し中に読み取れるUTF-8とし、長さが0のときだけ`NULL`を指定できます。
///
/// 出力先には互いに重ならない、型に合わせて整列した書き込み可能な領域を指定します。容量照会では`output.data`を`NULL`、`output.capacity`を0にします。
///
/// ## Ownership
///
/// 入力文字列の領域は呼び出し後に保持しません。
///
/// ## Thread Safety
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_clipboard_copy_text(MochiosMutableBuffer output, uint64_t *required_length, uint8_t *has_text);
/// 指定したコンテンツタイプで空の書き込み領域を作成します。
///
/// まだクリップボードは変更しません。
///
/// ## Parameters
///
/// * `content_type_data` コンテンツタイプの識別子です。
/// * `content_type_length` `content_type_data`から読み取るバイト数です。
///
/// ## Returns
///
/// 新しい書き込み用のバイト列へのポインタです。
///
/// 失敗時は`NULL`を返します。`mochios_last_status`で状態を確認してください。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタまたは長さが正の文字列の先頭が`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_UTF8` 文字列として扱うデータがUTF-8ではありません。
/// * `MOCHIOS_STATUS_INVALID_ARGUMENT` コンテンツタイプが空です。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// 入力文字列は指定バイト数を呼び出し中に読み取れるUTF-8とし、長さが0のときだけ`NULL`を指定できます。
///
/// ## Ownership
///
/// 入力文字列の領域は呼び出し後に保持しません。
///
/// 返されたハンドルは`mochios_clipboard_write_destroy`で一度だけ解放します。
///
/// ## Thread Safety
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
MochiosClipboardWrite *mochios_clipboard_write_create_utf8(const uint8_t *content_type_data, size_t content_type_length);
/// 書き込み待ちのバイト列の末尾に1バイトを追加します。
///
/// ## Parameters
///
/// * `handle` 書き込み用のバイト列です。
/// * `byte` 末尾に追加する値です。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタが`NULL`です。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_clipboard_write_push(MochiosClipboardWrite *handle, uint8_t byte);
/// 蓄えたバイト列を指定済みのコンテンツタイプでクリップボードに反映します。
///
/// 反映後も内容を保持します。
///
/// ## Parameters
///
/// * `handle` 書き込み用のバイト列です。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタが`NULL`です。
/// * `MOCHIOS_STATUS_UNSUPPORTED_PLATFORM` 実行環境がこのサービスに対応していません。
/// * `MOCHIOS_STATUS_SYSTEM_ERROR` サービスへの要求に失敗しました。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_clipboard_write_commit(MochiosClipboardWrite *handle);
/// 書き込み用のバイト列を解放します。
///
/// `NULL`なら何もしません。
///
/// ## Parameters
///
/// * `handle` 書き込み用のバイト列です。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 呼び出し後は同じハンドルを再利用したり再度解放したりしないでください。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// @since 27.0-dp.1
void mochios_clipboard_write_destroy(MochiosClipboardWrite *handle);
/// クリップボードの内容を型情報とともに取得します。
///
/// ## Returns
///
/// 新しい読み取った内容へのポインタです。
///
/// 対象なしでは`NULL`で状態は成功です。`mochios_last_result_has_value`は取得時だけ1になります。失敗時は`NULL`を返します。`mochios_last_status`で状態を確認してください。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_INVALID_UTF8` 文字列として扱うデータがUTF-8ではありません。
/// * `MOCHIOS_STATUS_UNSUPPORTED_PLATFORM` 実行環境がこのサービスに対応していません。
/// * `MOCHIOS_STATUS_SYSTEM_ERROR` サービスへの要求に失敗しました。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Ownership
///
/// 返されたハンドルは`mochios_clipboard_content_destroy`で一度だけ解放します。
///
/// ## Thread Safety
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
MochiosClipboardContent *mochios_clipboard_read_content(void);
/// 読み取り時のコンテンツタイプを文字列結果にコピーします。
///
/// 成功後に`mochios_last_result_has_value`で有無を確認し、`mochios_last_result_string_data`と`mochios_last_result_string_length`で読み取ります。
///
/// ## Parameters
///
/// * `handle` 読み取った内容です。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタが`NULL`です。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_clipboard_content_type(const MochiosClipboardContent *handle);
/// 取得したバイト列の読み取り範囲を調べます。
///
/// ## Parameters
///
/// * `handle` 読み取った内容です。
///
/// ## Returns
///
/// 内容のバイト数です。
///
/// `NULL`では0です。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// @since 27.0-dp.1
size_t mochios_clipboard_content_length(const MochiosClipboardContent *handle);
/// 取得した内容から指定位置の1バイトを読み取ります。
///
/// ## Parameters
///
/// * `handle` 読み取った内容です。
/// * `index` 先頭を0とする添字です。
///
/// ## Returns
///
/// 読み取った値です。
///
/// 失敗時も0を返すため`mochios_last_status`で区別してください。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタが`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_ARGUMENT` 添字が要素数以上です。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
uint8_t mochios_clipboard_content_byte(const MochiosClipboardContent *handle, size_t index);
/// 読み取った内容を解放します。
///
/// `NULL`なら何もしません。
///
/// ## Parameters
///
/// * `handle` 読み取った内容です。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 呼び出し後は同じハンドルを再利用したり再度解放したりしないでください。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// @since 27.0-dp.1
void mochios_clipboard_content_destroy(MochiosClipboardContent *handle);

/// コンテンツタイプの識別子を検証し、ASCII小文字に統一して文字列結果に格納します。
///
/// 成功後に`mochios_last_result_has_value`で有無を確認し、`mochios_last_result_string_data`と`mochios_last_result_string_length`で読み取ります。
///
/// ## Parameters
///
/// * `data` コンテンツタイプの識別子です。
/// * `length` `data`から読み取るバイト数です。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタまたは長さが正の文字列の先頭が`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_UTF8` 文字列として扱うデータがUTF-8ではありません。
/// * `MOCHIOS_STATUS_INVALID_ARGUMENT` 識別子に`/`がないか、ASCII英数字と`/`、`+`、`-`、`.`、`;`、`=`以外の文字を含みます。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// 入力文字列は指定バイト数を呼び出し中に読み取れるUTF-8とし、長さが0のときだけ`NULL`を指定できます。
///
/// ## Ownership
///
/// 入力文字列の領域は呼び出し後に保持しません。
///
/// ## Thread Safety
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_content_type_parse_utf8(const uint8_t *data, size_t length);
/// ファイルを開かずにパスの拡張子からコンテンツタイプを推定し、文字列結果に格納します。
///
/// 判別できない場合は`application/octet-stream`です。成功後に`mochios_last_result_has_value`で有無を確認し、`mochios_last_result_string_data`と`mochios_last_result_string_length`で読み取ります。
///
/// ## Parameters
///
/// * `data` 判定対象のパスです。
/// * `length` `data`から読み取るバイト数です。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタまたは長さが正の文字列の先頭が`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_UTF8` 文字列として扱うデータがUTF-8ではありません。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// 入力文字列は指定バイト数を呼び出し中に読み取れるUTF-8とし、長さが0のときだけ`NULL`を指定できます。
///
/// ## Ownership
///
/// 入力文字列の領域は呼び出し後に保持しません。
///
/// ## Thread Safety
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_content_type_for_path_utf8(const uint8_t *data, size_t length);
/// 先頭のピリオドを除き、大文字と小文字を区別せずに拡張子を検索します。
///
/// 文字列結果には対応する型か`application/octet-stream`を格納します。成功後に`mochios_last_result_has_value`で有無を確認し、`mochios_last_result_string_data`と`mochios_last_result_string_length`で読み取ります。
///
/// ## Parameters
///
/// * `data` 判定対象の拡張子です。
/// * `length` `data`から読み取るバイト数です。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタまたは長さが正の文字列の先頭が`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_UTF8` 文字列として扱うデータがUTF-8ではありません。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// 入力文字列は指定バイト数を呼び出し中に読み取れるUTF-8とし、長さが0のときだけ`NULL`を指定できます。
///
/// ## Ownership
///
/// 入力文字列の領域は呼び出し後に保持しません。
///
/// ## Thread Safety
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_content_type_for_extension_utf8(const uint8_t *data, size_t length);
/// 二つの識別子を正規化し、組み込みの型階層で適合性を調べます。
///
/// ## Parameters
///
/// * `value_data` 対象の値です。
/// * `value_length` `value_data`から読み取るバイト数です。
/// * `parent_data` 適合先のコンテンツタイプです。
/// * `parent_length` `parent_data`から読み取るバイト数です。
///
/// ## Returns
///
/// 同一型、親が`application/octet-stream`、または親が`text/plain`で対象が`text/plain;`で始まる場合は1です。
///
/// 入力不正を含むその他の場合は0で、通常の状態コードは更新しません。
///
/// ## Safety
///
/// 入力文字列は指定バイト数を呼び出し中に読み取れるUTF-8とし、長さが0のときだけ`NULL`を指定できます。
///
/// ## Ownership
///
/// 入力文字列の領域は呼び出し後に保持しません。
///
/// @since 27.0-dp.1
uint8_t mochios_content_type_conforms_utf8(const uint8_t *value_data, size_t value_length, const uint8_t *parent_data, size_t parent_length);
/// コンテンツタイプに対応する推奨拡張子を文字列結果に設定します。
///
/// 対応がなければ値なしで成功します。成功後に`mochios_last_result_has_value`で有無を確認し、`mochios_last_result_string_data`と`mochios_last_result_string_length`で読み取ります。
///
/// ## Parameters
///
/// * `data` コンテンツタイプの識別子です。
/// * `length` `data`から読み取るバイト数です。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタまたは長さが正の文字列の先頭が`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_UTF8` 文字列として扱うデータがUTF-8ではありません。
/// * `MOCHIOS_STATUS_INVALID_ARGUMENT` 識別子に`/`がないか、ASCII英数字と`/`、`+`、`-`、`.`、`;`、`=`以外の文字を含みます。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// 入力文字列は指定バイト数を呼び出し中に読み取れるUTF-8とし、長さが0のときだけ`NULL`を指定できます。
///
/// ## Ownership
///
/// 入力文字列の領域は呼び出し後に保持しません。
///
/// ## Thread Safety
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_content_type_preferred_extension_utf8(const uint8_t *data, size_t length);

/// 指定の役割で使用する既定のアプリケーションの変更をOSに提案します。
///
/// 通常のアプリケーションは自分が宣言した型だけを提案できます。
///
/// ## Parameters
///
/// * `extension` 照合する拡張子です。
/// * `content_type` コンテンツタイプの識別子です。
/// * `bundle_id` アプリケーションのバンドルIDです。
/// * `role_bits` 閲覧、編集、または両方を表す1、2、3のいずれかです。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタまたは長さが正の文字列の先頭が`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_UTF8` 文字列として扱うデータがUTF-8ではありません。
/// * `MOCHIOS_STATUS_INVALID_ARGUMENT` 拡張子と型がともに空、役割が不正、または指定するバンドルIDが空です。
/// * `MOCHIOS_STATUS_UNSUPPORTED_PLATFORM` 実行環境がこのサービスに対応していません。
/// * `MOCHIOS_STATUS_SYSTEM_ERROR` サービスへの要求に失敗しました。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// 入力文字列は指定バイト数を呼び出し中に読み取れるUTF-8とし、長さが0のときだけ`NULL`を指定できます。
///
/// ## Ownership
///
/// 入力文字列の領域は呼び出し後に保持しません。
///
/// ## Thread Safety
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_association_set(MochiosStringView extension, MochiosStringView content_type, MochiosStringView bundle_id, uint16_t role_bits);
/// 指定した型と役割の既定の関連付けを解除するようOSに要求します。
///
/// ## Parameters
///
/// * `extension` 照合する拡張子です。
/// * `content_type` コンテンツタイプの識別子です。
/// * `role_bits` 閲覧、編集、または両方を表す1、2、3のいずれかです。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタまたは長さが正の文字列の先頭が`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_UTF8` 文字列として扱うデータがUTF-8ではありません。
/// * `MOCHIOS_STATUS_INVALID_ARGUMENT` 拡張子と型がともに空、役割が不正、または指定するバンドルIDが空です。
/// * `MOCHIOS_STATUS_UNSUPPORTED_PLATFORM` 実行環境がこのサービスに対応していません。
/// * `MOCHIOS_STATUS_SYSTEM_ERROR` サービスへの要求に失敗しました。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// 入力文字列は指定バイト数を呼び出し中に読み取れるUTF-8とし、長さが0のときだけ`NULL`を指定できます。
///
/// ## Ownership
///
/// 入力文字列の領域は呼び出し後に保持しません。
///
/// ## Thread Safety
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_association_remove(MochiosStringView extension, MochiosStringView content_type, uint16_t role_bits);
/// 既定のアプリケーションのバンドルIDを検索し、出力バッファにコピーします。
///
/// mochiOSでは`file-association.read`が必要です。
///
/// ## Parameters
///
/// * `extension` 照合する拡張子です。
/// * `content_type` コンテンツタイプの識別子です。
/// * `role_bits` 閲覧、編集、または両方を表す1、2、3のいずれかです。
/// * `output` 終端のゼロを含めず書き込む領域です。
/// * `required_length` 容量不足でも必要バイト数を受け取る出力先です。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタまたは長さが正の文字列の先頭が`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_UTF8` 文字列として扱うデータがUTF-8ではありません。
/// * `MOCHIOS_STATUS_INVALID_ARGUMENT` 拡張子と型がともに空、役割が不正、または指定するバンドルIDが空です。
/// * `MOCHIOS_STATUS_BUFFER_TOO_SMALL` 容量が不足しています。必要量を通知し、バッファには書き込みません。
/// * `MOCHIOS_STATUS_UNSUPPORTED_PLATFORM` 実行環境がこのサービスに対応していません。
/// * `MOCHIOS_STATUS_SYSTEM_ERROR` サービスへの要求に失敗しました。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// 入力文字列は指定バイト数を呼び出し中に読み取れるUTF-8とし、長さが0のときだけ`NULL`を指定できます。
///
/// 出力先には互いに重ならない、型に合わせて整列した書き込み可能な領域を指定します。容量照会では`output.data`を`NULL`、`output.capacity`を0にします。
///
/// ## Ownership
///
/// 入力文字列の領域は呼び出し後に保持しません。
///
/// ## Thread Safety
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_association_resolve(MochiosStringView extension, MochiosStringView content_type, uint16_t role_bits, MochiosMutableBuffer output, uint64_t *required_length);
/// 指定の役割で使用する既定のアプリケーションの変更をOSに提案します。
///
/// 通常のアプリケーションは自分が宣言した型だけを提案できます。
///
/// ## Parameters
///
/// * `extension_data` 照合する拡張子です。
/// * `extension_length` `extension_data`から読み取るバイト数です。
/// * `content_type_data` コンテンツタイプの識別子です。
/// * `content_type_length` `content_type_data`から読み取るバイト数です。
/// * `bundle_id_data` アプリケーションのバンドルIDです。
/// * `bundle_id_length` `bundle_id_data`から読み取るバイト数です。
/// * `role_bits` 閲覧、編集、または両方を表す1、2、3のいずれかです。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタまたは長さが正の文字列の先頭が`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_UTF8` 文字列として扱うデータがUTF-8ではありません。
/// * `MOCHIOS_STATUS_INVALID_ARGUMENT` 拡張子と型がともに空、役割が不正、または指定するバンドルIDが空です。
/// * `MOCHIOS_STATUS_UNSUPPORTED_PLATFORM` 実行環境がこのサービスに対応していません。
/// * `MOCHIOS_STATUS_SYSTEM_ERROR` サービスへの要求に失敗しました。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// 入力文字列は指定バイト数を呼び出し中に読み取れるUTF-8とし、長さが0のときだけ`NULL`を指定できます。
///
/// ## Ownership
///
/// 入力文字列の領域は呼び出し後に保持しません。
///
/// ## Thread Safety
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_association_set_utf8(const uint8_t *extension_data, size_t extension_length, const uint8_t *content_type_data, size_t content_type_length, const uint8_t *bundle_id_data, size_t bundle_id_length, uint16_t role_bits);
/// 指定した型と役割の既定の関連付けを解除するようOSに要求します。
///
/// ## Parameters
///
/// * `extension_data` 照合する拡張子です。
/// * `extension_length` `extension_data`から読み取るバイト数です。
/// * `content_type_data` コンテンツタイプの識別子です。
/// * `content_type_length` `content_type_data`から読み取るバイト数です。
/// * `role_bits` 閲覧、編集、または両方を表す1、2、3のいずれかです。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタまたは長さが正の文字列の先頭が`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_UTF8` 文字列として扱うデータがUTF-8ではありません。
/// * `MOCHIOS_STATUS_INVALID_ARGUMENT` 拡張子と型がともに空、役割が不正、または指定するバンドルIDが空です。
/// * `MOCHIOS_STATUS_UNSUPPORTED_PLATFORM` 実行環境がこのサービスに対応していません。
/// * `MOCHIOS_STATUS_SYSTEM_ERROR` サービスへの要求に失敗しました。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// 入力文字列は指定バイト数を呼び出し中に読み取れるUTF-8とし、長さが0のときだけ`NULL`を指定できます。
///
/// ## Ownership
///
/// 入力文字列の領域は呼び出し後に保持しません。
///
/// ## Thread Safety
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_association_remove_utf8(const uint8_t *extension_data, size_t extension_length, const uint8_t *content_type_data, size_t content_type_length, uint16_t role_bits);
/// 既定のアプリケーションのバンドルIDを検索し、文字列結果に設定します。
///
/// mochiOSでは`file-association.read`が必要です。成功後に`mochios_last_result_has_value`で有無を確認し、`mochios_last_result_string_data`と`mochios_last_result_string_length`で読み取ります。
///
/// ## Parameters
///
/// * `extension_data` 照合する拡張子です。
/// * `extension_length` `extension_data`から読み取るバイト数です。
/// * `content_type_data` コンテンツタイプの識別子です。
/// * `content_type_length` `content_type_data`から読み取るバイト数です。
/// * `role_bits` 閲覧、編集、または両方を表す1、2、3のいずれかです。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタまたは長さが正の文字列の先頭が`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_UTF8` 文字列として扱うデータがUTF-8ではありません。
/// * `MOCHIOS_STATUS_INVALID_ARGUMENT` 拡張子と型がともに空、役割が不正、または指定するバンドルIDが空です。
/// * `MOCHIOS_STATUS_UNSUPPORTED_PLATFORM` 実行環境がこのサービスに対応していません。
/// * `MOCHIOS_STATUS_SYSTEM_ERROR` サービスへの要求に失敗しました。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// 入力文字列は指定バイト数を呼び出し中に読み取れるUTF-8とし、長さが0のときだけ`NULL`を指定できます。
///
/// ## Ownership
///
/// 入力文字列の領域は呼び出し後に保持しません。
///
/// ## Thread Safety
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_association_resolve_utf8(const uint8_t *extension_data, size_t extension_length, const uint8_t *content_type_data, size_t content_type_length, uint16_t role_bits);
/// 指定した型と役割を扱えるアプリケーションの一覧を取得します。
///
/// mochiOSでは`file-association.read`が必要です。
///
/// ## Parameters
///
/// * `extension_data` 照合する拡張子です。
/// * `extension_length` `extension_data`から読み取るバイト数です。
/// * `content_type_data` コンテンツタイプの識別子です。
/// * `content_type_length` `content_type_data`から読み取るバイト数です。
/// * `role_bits` 閲覧、編集、または両方を表す1、2、3のいずれかです。
///
/// ## Returns
///
/// 新しい候補一覧へのポインタです。
///
/// 失敗時は`NULL`を返します。`mochios_last_status`で状態を確認してください。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタまたは長さが正の文字列の先頭が`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_UTF8` 文字列として扱うデータがUTF-8ではありません。
/// * `MOCHIOS_STATUS_INVALID_ARGUMENT` 拡張子と型がともに空、役割が不正、または指定するバンドルIDが空です。
/// * `MOCHIOS_STATUS_UNSUPPORTED_PLATFORM` 実行環境がこのサービスに対応していません。
/// * `MOCHIOS_STATUS_SYSTEM_ERROR` サービスへの要求に失敗しました。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// 入力文字列は指定バイト数を呼び出し中に読み取れるUTF-8とし、長さが0のときだけ`NULL`を指定できます。
///
/// ## Ownership
///
/// 入力文字列の領域は呼び出し後に保持しません。
///
/// 返されたハンドルは`mochios_association_handlers_destroy`で一度だけ解放します。
///
/// ## Thread Safety
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
MochiosAssociationHandlers *mochios_association_handlers_utf8(const uint8_t *extension_data, size_t extension_length, const uint8_t *content_type_data, size_t content_type_length, uint16_t role_bits);
/// 検索結果に含まれるアプリケーションを数えます。
///
/// ## Parameters
///
/// * `handlers` 候補一覧です。
///
/// ## Returns
///
/// 候補数です。
///
/// `NULL`では0です。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// @since 27.0-dp.1
size_t mochios_association_handlers_count(const MochiosAssociationHandlers *handlers);
/// 指定位置の候補のバンドルIDを文字列結果にコピーします。
///
/// 成功後に`mochios_last_result_has_value`で有無を確認し、`mochios_last_result_string_data`と`mochios_last_result_string_length`で読み取ります。
///
/// ## Parameters
///
/// * `handlers` 候補一覧です。
/// * `index` 先頭を0とする添字です。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタが`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_ARGUMENT` 添字が要素数以上です。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_association_handlers_bundle_id(const MochiosAssociationHandlers *handlers, size_t index);
/// 指定位置の候補の表示名を文字列結果にコピーします。
///
/// 成功後に`mochios_last_result_has_value`で有無を確認し、`mochios_last_result_string_data`と`mochios_last_result_string_length`で読み取ります。
///
/// ## Parameters
///
/// * `handlers` 候補一覧です。
/// * `index` 先頭を0とする添字です。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタが`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_ARGUMENT` 添字が要素数以上です。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_association_handlers_name(const MochiosAssociationHandlers *handlers, size_t index);
/// 候補一覧を解放します。
///
/// `NULL`なら何もしません。
///
/// ## Parameters
///
/// * `handlers` 候補一覧です。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 呼び出し後は同じハンドルを再利用したり再度解放したりしないでください。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// @since 27.0-dp.1
void mochios_association_handlers_destroy(MochiosAssociationHandlers *handlers);

/// 既定のアプリケーションで書類を開くようワークスペースに要求します。
///
/// mochiOSでは読み取り、シーク、転送の権限を持つファイルハンドルが必要です。
///
/// ## Parameters
///
/// * `path` 書類のパスです。
/// * `content_type` コンテンツタイプの識別子です。
/// * `role_bits` 閲覧、編集、または両方を表す1、2、3のいずれかです。
/// * `process_id` 成功時に起動先のプロセスIDを受け取る出力先です。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタまたは長さが正の文字列の先頭が`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_UTF8` 文字列として扱うデータがUTF-8ではありません。
/// * `MOCHIOS_STATUS_INVALID_ARGUMENT` パス、型、指定したバンドルIDのいずれかが空か、役割が不正です。
/// * `MOCHIOS_STATUS_UNSUPPORTED_PLATFORM` 実行環境がこのサービスに対応していません。
/// * `MOCHIOS_STATUS_SYSTEM_ERROR` サービスへの要求に失敗しました。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// 入力文字列は指定バイト数を呼び出し中に読み取れるUTF-8とし、長さが0のときだけ`NULL`を指定できます。
///
/// 出力先には互いに重ならない、型に合わせて整列した書き込み可能な領域を指定します。
///
/// ## Ownership
///
/// 入力文字列の領域は呼び出し後に保持しません。
///
/// ## Thread Safety
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_document_open(MochiosStringView path, MochiosStringView content_type, uint16_t role_bits, uint64_t *process_id);
/// バンドルIDで指定したアプリケーションで書類を開くようワークスペースに要求します。
///
/// mochiOSでは読み取り、シーク、転送の権限を持つファイルハンドルが必要です。
///
/// ## Parameters
///
/// * `path` 書類のパスです。
/// * `content_type` コンテンツタイプの識別子です。
/// * `bundle_id` アプリケーションのバンドルIDです。
/// * `role_bits` 閲覧、編集、または両方を表す1、2、3のいずれかです。
/// * `process_id` 成功時に起動先のプロセスIDを受け取る出力先です。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタまたは長さが正の文字列の先頭が`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_UTF8` 文字列として扱うデータがUTF-8ではありません。
/// * `MOCHIOS_STATUS_INVALID_ARGUMENT` パス、型、指定したバンドルIDのいずれかが空か、役割が不正です。
/// * `MOCHIOS_STATUS_UNSUPPORTED_PLATFORM` 実行環境がこのサービスに対応していません。
/// * `MOCHIOS_STATUS_SYSTEM_ERROR` サービスへの要求に失敗しました。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// 入力文字列は指定バイト数を呼び出し中に読み取れるUTF-8とし、長さが0のときだけ`NULL`を指定できます。
///
/// 出力先には互いに重ならない、型に合わせて整列した書き込み可能な領域を指定します。
///
/// ## Ownership
///
/// 入力文字列の領域は呼び出し後に保持しません。
///
/// ## Thread Safety
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_document_open_with(MochiosStringView path, MochiosStringView content_type, MochiosStringView bundle_id, uint16_t role_bits, uint64_t *process_id);
/// 既定のアプリケーションで書類を開くようワークスペースに要求します。
///
/// mochiOSでは読み取り、シーク、転送の権限を持つファイルハンドルが必要です。成功時のプロセスIDは`mochios_last_result_u64`で取得します。失敗時は0です。
///
/// ## Parameters
///
/// * `path_data` 書類のパスです。
/// * `path_length` `path_data`から読み取るバイト数です。
/// * `content_type_data` コンテンツタイプの識別子です。
/// * `content_type_length` `content_type_data`から読み取るバイト数です。
/// * `role_bits` 閲覧、編集、または両方を表す1、2、3のいずれかです。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタまたは長さが正の文字列の先頭が`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_UTF8` 文字列として扱うデータがUTF-8ではありません。
/// * `MOCHIOS_STATUS_INVALID_ARGUMENT` パス、型、指定したバンドルIDのいずれかが空か、役割が不正です。
/// * `MOCHIOS_STATUS_UNSUPPORTED_PLATFORM` 実行環境がこのサービスに対応していません。
/// * `MOCHIOS_STATUS_SYSTEM_ERROR` サービスへの要求に失敗しました。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// 入力文字列は指定バイト数を呼び出し中に読み取れるUTF-8とし、長さが0のときだけ`NULL`を指定できます。
///
/// ## Ownership
///
/// 入力文字列の領域は呼び出し後に保持しません。
///
/// ## Thread Safety
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_document_open_utf8(const uint8_t *path_data, size_t path_length, const uint8_t *content_type_data, size_t content_type_length, uint16_t role_bits);
/// バンドルIDで指定したアプリケーションで書類を開くようワークスペースに要求します。
///
/// mochiOSでは読み取り、シーク、転送の権限を持つファイルハンドルが必要です。成功時のプロセスIDは`mochios_last_result_u64`で取得します。失敗時は0です。
///
/// ## Parameters
///
/// * `path_data` 書類のパスです。
/// * `path_length` `path_data`から読み取るバイト数です。
/// * `content_type_data` コンテンツタイプの識別子です。
/// * `content_type_length` `content_type_data`から読み取るバイト数です。
/// * `bundle_id_data` アプリケーションのバンドルIDです。
/// * `bundle_id_length` `bundle_id_data`から読み取るバイト数です。
/// * `role_bits` 閲覧、編集、または両方を表す1、2、3のいずれかです。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタまたは長さが正の文字列の先頭が`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_UTF8` 文字列として扱うデータがUTF-8ではありません。
/// * `MOCHIOS_STATUS_INVALID_ARGUMENT` パス、型、指定したバンドルIDのいずれかが空か、役割が不正です。
/// * `MOCHIOS_STATUS_UNSUPPORTED_PLATFORM` 実行環境がこのサービスに対応していません。
/// * `MOCHIOS_STATUS_SYSTEM_ERROR` サービスへの要求に失敗しました。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// 入力文字列は指定バイト数を呼び出し中に読み取れるUTF-8とし、長さが0のときだけ`NULL`を指定できます。
///
/// ## Ownership
///
/// 入力文字列の領域は呼び出し後に保持しません。
///
/// ## Thread Safety
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_document_open_with_utf8(const uint8_t *path_data, size_t path_length, const uint8_t *content_type_data, size_t content_type_length, const uint8_t *bundle_id_data, size_t bundle_id_length, uint16_t role_bits);
/// ユーザー通知を送信し、発行された通知IDを`mochios_last_result_u64`に記録します。
///
/// 失敗時の値は0です。
///
/// ## Parameters
///
/// * `bundle_id_data` アプリケーションのバンドルIDです。
/// * `bundle_id_length` `bundle_id_data`から読み取るバイト数です。
/// * `title_data` 表示する見出しです。
/// * `title_length` `title_data`から読み取るバイト数です。
/// * `body_data` 通知の本文です。
/// * `body_length` `body_data`から読み取るバイト数です。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタまたは長さが正の文字列の先頭が`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_UTF8` 文字列として扱うデータがUTF-8ではありません。
/// * `MOCHIOS_STATUS_INVALID_ARGUMENT` バンドルIDはASCII英数字と`.`、`-`、`_`で1～255バイト、見出しは1～128バイト、本文は1～1024バイトに限ります。制御文字は本文の改行とタブだけを許可します。
/// * `MOCHIOS_STATUS_UNSUPPORTED_PLATFORM` 実行環境がこのサービスに対応していません。
/// * `MOCHIOS_STATUS_SYSTEM_ERROR` サービスへの要求に失敗しました。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// 入力文字列は指定バイト数を呼び出し中に読み取れるUTF-8とし、長さが0のときだけ`NULL`を指定できます。
///
/// ## Ownership
///
/// 入力文字列の領域は呼び出し後に保持しません。
///
/// ## Thread Safety
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_notification_deliver_utf8(const uint8_t *bundle_id_data, size_t bundle_id_length, const uint8_t *title_data, size_t title_length, const uint8_t *body_data, size_t body_length);
/// バンドルIDと項目IDをコピーし、見出しも行もないカードを準備します。
///
/// 公開時に内容を検証します。
///
/// ## Parameters
///
/// * `bundle_id_data` アプリケーションのバンドルIDです。
/// * `bundle_id_length` `bundle_id_data`から読み取るバイト数です。
/// * `item_id_data` カードを識別する項目IDです。
/// * `item_id_length` `item_id_data`から読み取るバイト数です。
///
/// ## Returns
///
/// 新しいコントロールセンターの項目へのポインタです。
///
/// 失敗時は`NULL`を返します。`mochios_last_status`で状態を確認してください。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタまたは長さが正の文字列の先頭が`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_UTF8` 文字列として扱うデータがUTF-8ではありません。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// 入力文字列は指定バイト数を呼び出し中に読み取れるUTF-8とし、長さが0のときだけ`NULL`を指定できます。
///
/// ## Ownership
///
/// 入力文字列の領域は呼び出し後に保持しません。
///
/// 返されたハンドルは`mochios_control_center_item_destroy`で一度だけ解放します。
///
/// ## Thread Safety
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
MochiosControlCenterItem *mochios_control_center_item_create_utf8(const uint8_t *bundle_id_data, size_t bundle_id_length, const uint8_t *item_id_data, size_t item_id_length);
/// 公開するカードの見出しを置き換えます。
///
/// ## Parameters
///
/// * `item` コントロールセンターの項目です。
/// * `data` カードの見出しです。
/// * `length` `data`から読み取るバイト数です。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタまたは長さが正の文字列の先頭が`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_UTF8` 文字列として扱うデータがUTF-8ではありません。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// 入力文字列は指定バイト数を呼び出し中に読み取れるUTF-8とし、長さが0のときだけ`NULL`を指定できます。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// 入力文字列の領域は呼び出し後に保持しません。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_control_center_item_set_title_utf8(MochiosControlCenterItem *item, const uint8_t *data, size_t length);
/// カードの末尾にラベルと値の組を追加します。
///
/// 行数の上限は公開時に検査します。
///
/// ## Parameters
///
/// * `item` コントロールセンターの項目です。
/// * `label_data` 行のラベルです。
/// * `label_length` `label_data`から読み取るバイト数です。
/// * `value_data` 対象の値です。
/// * `value_length` `value_data`から読み取るバイト数です。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタまたは長さが正の文字列の先頭が`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_UTF8` 文字列として扱うデータがUTF-8ではありません。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// 入力文字列は指定バイト数を呼び出し中に読み取れるUTF-8とし、長さが0のときだけ`NULL`を指定できます。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// 入力文字列の領域は呼び出し後に保持しません。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_control_center_item_add_row_utf8(MochiosControlCenterItem *item, const uint8_t *label_data, size_t label_length, const uint8_t *value_data, size_t value_length);
/// 設定した見出しと行からカードを組み立て、コントロールセンターに公開します。
///
/// ## Parameters
///
/// * `item` コントロールセンターの項目です。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタが`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_ARGUMENT` バンドルIDはASCII英数字と`.`、`-`、`_`で1～255バイト、項目IDはASCII小文字と数字と`-`で1～64バイトです。見出しは1～96バイト、行は1～4行で区切りを含めて2048バイト以内です。見出しと各欄に空文字列や制御文字は使えません。
/// * `MOCHIOS_STATUS_UNSUPPORTED_PLATFORM` 実行環境がこのサービスに対応していません。
/// * `MOCHIOS_STATUS_SYSTEM_ERROR` サービスへの要求に失敗しました。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_control_center_item_publish(MochiosControlCenterItem *item);
/// コントロールセンターの項目を解放します。
///
/// `NULL`なら何もしません。
///
/// ## Parameters
///
/// * `item` コントロールセンターの項目です。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 呼び出し後は同じハンドルを再利用したり再度解放したりしないでください。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// @since 27.0-dp.1
void mochios_control_center_item_destroy(MochiosControlCenterItem *item);
/// ウィンドウを表示せずにエラー通知用のアラートを作成します。
///
/// ## Returns
///
/// 新しいアラートへのポインタです。
///
/// 失敗時は`NULL`を返します。`mochios_last_status`で状態を確認してください。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Ownership
///
/// 返されたハンドルは`mochios_alert_destroy`で一度だけ解放します。
///
/// ## Thread Safety
///
/// 作成と操作、解放は同じUIスレッドで実行してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
MochiosAlert *mochios_alert_create(void);
/// 前のアラートがあれば閉じ、指定した見出しとメッセージで新しい表示を要求します。
///
/// ## Parameters
///
/// * `alert` アラートです。
/// * `title_data` 表示する見出しです。
/// * `title_length` `title_data`から読み取るバイト数です。
/// * `message_data` 表示するエラーメッセージです。
/// * `message_length` `message_data`から読み取るバイト数です。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタまたは長さが正の文字列の先頭が`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_UTF8` 文字列として扱うデータがUTF-8ではありません。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// 入力文字列は指定バイト数を呼び出し中に読み取れるUTF-8とし、長さが0のときだけ`NULL`を指定できます。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// 入力文字列の領域は呼び出し後に保持しません。
///
/// ## Thread Safety
///
/// 作成と操作、解放は同じUIスレッドで実行してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_alert_present_error_utf8(MochiosAlert *alert, const uint8_t *title_data, size_t title_length, const uint8_t *message_data, size_t message_length);
/// 表示中のアラートの追跡を解除してウィンドウを閉じます。
///
/// 表示がなければ何もしません。
///
/// ## Parameters
///
/// * `alert` アラートです。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタが`NULL`です。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 作成と操作、解放は同じUIスレッドで実行してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_alert_dismiss(MochiosAlert *alert);
/// アラートが表示用ウィンドウを保持しているか調べます。
///
/// ## Parameters
///
/// * `alert` アラートです。
///
/// ## Returns
///
/// 保持していれば1、未表示または`NULL`なら0です。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 作成と操作、解放は同じUIスレッドで実行してください。
///
/// @since 27.0-dp.1
uint8_t mochios_alert_is_visible(const MochiosAlert *alert);
/// アラートを解放します。
///
/// `NULL`なら何もしません。
///
/// ## Parameters
///
/// * `alert` アラートです。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 呼び出し後は同じハンドルを再利用したり再度解放したりしないでください。
///
/// ## Thread Safety
///
/// 作成と操作、解放は同じUIスレッドで実行してください。
///
/// @since 27.0-dp.1
void mochios_alert_destroy(MochiosAlert *alert);
/// 開く書類を選ぶパネルを作成します。
///
/// 初期状態ではコンテンツタイプを限定しません。
///
/// ## Parameters
///
/// * `title_data` 表示する見出しです。
/// * `title_length` `title_data`から読み取るバイト数です。
/// * `initial_data` 初期ディレクトリ（空なら未指定）です。
/// * `initial_length` `initial_data`から読み取るバイト数です。
/// * `root_data` 移動範囲のルートディレクトリ（空なら未指定）です。
/// * `root_length` `root_data`から読み取るバイト数です。
///
/// ## Returns
///
/// 新しい書類選択パネルへのポインタです。
///
/// 失敗時は`NULL`を返します。`mochios_last_status`で状態を確認してください。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタまたは長さが正の文字列の先頭が`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_UTF8` 文字列として扱うデータがUTF-8ではありません。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// 入力文字列は指定バイト数を呼び出し中に読み取れるUTF-8とし、長さが0のときだけ`NULL`を指定できます。
///
/// ## Ownership
///
/// 入力文字列の領域は呼び出し後に保持しません。
///
/// 返されたハンドルは`mochios_open_panel_destroy`で一度だけ解放します。
///
/// ## Thread Safety
///
/// 作成と操作、解放は同じUIスレッドで実行してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
MochiosOpenPanel *mochios_open_panel_create_utf8(const uint8_t *title_data, size_t title_length, const uint8_t *initial_data, size_t initial_length, const uint8_t *root_data, size_t root_length);
/// 書類選択パネルの表示を現在の設定で要求します。
///
/// 選択結果は後で取り出します。
///
/// ## Parameters
///
/// * `panel` 書類選択パネルです。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタが`NULL`です。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 作成と操作、解放は同じUIスレッドで実行してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_open_panel_show(MochiosOpenPanel *panel);
/// 書類選択パネルで許可するコンテンツタイプを追加します。
///
/// ## Parameters
///
/// * `panel` 書類選択パネルです。
/// * `data` コンテンツタイプの識別子です。
/// * `length` `data`から読み取るバイト数です。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタまたは長さが正の文字列の先頭が`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_UTF8` 文字列として扱うデータがUTF-8ではありません。
/// * `MOCHIOS_STATUS_INVALID_ARGUMENT` 識別子に`/`がないか、ASCII英数字と`/`、`+`、`-`、`.`、`;`、`=`以外の文字を含みます。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// 入力文字列は指定バイト数を呼び出し中に読み取れるUTF-8とし、長さが0のときだけ`NULL`を指定できます。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// 入力文字列の領域は呼び出し後に保持しません。
///
/// ## Thread Safety
///
/// 作成と操作、解放は同じUIスレッドで実行してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_open_panel_allow_content_type_utf8(MochiosOpenPanel *panel, const uint8_t *data, size_t length);
/// 指定したディレクトリで選択パネルの表示を要求します。
///
/// システムパネルで移動先を指定する場合は絶対パスを使います。
///
/// ## Parameters
///
/// * `panel` 書類選択パネルです。
/// * `data` 移動先のディレクトリ（空なら指定なし）です。
/// * `length` `data`から読み取るバイト数です。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタまたは長さが正の文字列の先頭が`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_UTF8` 文字列として扱うデータがUTF-8ではありません。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// 入力文字列は指定バイト数を呼び出し中に読み取れるUTF-8とし、長さが0のときだけ`NULL`を指定できます。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// 入力文字列の領域は呼び出し後に保持しません。
///
/// ## Thread Safety
///
/// 作成と操作、解放は同じUIスレッドで実行してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_open_panel_show_at_utf8(MochiosOpenPanel *panel, const uint8_t *data, size_t length);
/// 書類選択パネルの表示状態を調べます。
///
/// ## Parameters
///
/// * `panel` 書類選択パネルです。
///
/// ## Returns
///
/// 表示中は1、非表示または`NULL`なら0です。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 作成と操作、解放は同じUIスレッドで実行してください。
///
/// @since 27.0-dp.1
uint8_t mochios_open_panel_is_visible(const MochiosOpenPanel *panel);
/// 書類選択パネルで選択したパスを消費し、文字列結果に移します。
///
/// 未選択なら値なしです。UTF-8で表せない部分は置換されます。成功後に`mochios_last_result_has_value`で有無を確認し、`mochios_last_result_string_data`と`mochios_last_result_string_length`で読み取ります。
///
/// ## Parameters
///
/// * `panel` 書類選択パネルです。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタが`NULL`です。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 作成と操作、解放は同じUIスレッドで実行してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_open_panel_take_selection(MochiosOpenPanel *panel);
/// 書類選択パネルのキャンセル通知を読み取り、フラグを解除します。
///
/// ## Parameters
///
/// * `panel` 書類選択パネルです。
///
/// ## Returns
///
/// 未取得の通知があれば1、なければ0です。
///
/// `NULL`でも0です。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 作成と操作、解放は同じUIスレッドで実行してください。
///
/// @since 27.0-dp.1
uint8_t mochios_open_panel_take_cancelled(MochiosOpenPanel *panel);
/// 書類選択パネルを解放します。
///
/// `NULL`なら何もしません。
///
/// ## Parameters
///
/// * `panel` 書類選択パネルです。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 呼び出し後は同じハンドルを再利用したり再度解放したりしないでください。
///
/// ## Thread Safety
///
/// 作成と操作、解放は同じUIスレッドで実行してください。
///
/// @since 27.0-dp.1
void mochios_open_panel_destroy(MochiosOpenPanel *panel);
/// 保存先の名前と置き換え確認の設定を持つパネルを作成します。
///
/// ファイルへの書き込みは呼び出し元が担当します。
///
/// ## Parameters
///
/// * `title_data` 表示する見出しです。
/// * `title_length` `title_data`から読み取るバイト数です。
/// * `suggested_data` 保存時に提案するファイル名です。
/// * `suggested_length` `suggested_data`から読み取るバイト数です。
/// * `initial_data` 初期ディレクトリ（空なら未指定）です。
/// * `initial_length` `initial_data`から読み取るバイト数です。
/// * `root_data` 移動範囲のルートディレクトリ（空なら未指定）です。
/// * `root_length` `root_data`から読み取るバイト数です。
/// * `confirms_replacement` 既存ファイルの置き換えを確認する場合は非ゼロ、確認しない場合は0です。
///
/// ## Returns
///
/// 新しい保存パネルへのポインタです。
///
/// 失敗時は`NULL`を返します。`mochios_last_status`で状態を確認してください。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタまたは長さが正の文字列の先頭が`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_UTF8` 文字列として扱うデータがUTF-8ではありません。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// 入力文字列は指定バイト数を呼び出し中に読み取れるUTF-8とし、長さが0のときだけ`NULL`を指定できます。
///
/// ## Ownership
///
/// 入力文字列の領域は呼び出し後に保持しません。
///
/// 返されたハンドルは`mochios_save_panel_destroy`で一度だけ解放します。
///
/// ## Thread Safety
///
/// 作成と操作、解放は同じUIスレッドで実行してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
MochiosSavePanel *mochios_save_panel_create_utf8(const uint8_t *title_data, size_t title_length, const uint8_t *suggested_data, size_t suggested_length, const uint8_t *initial_data, size_t initial_length, const uint8_t *root_data, size_t root_length, uint8_t confirms_replacement);
/// 保存パネルの表示を現在の設定で要求します。
///
/// 選択結果は後で取り出します。
///
/// ## Parameters
///
/// * `panel` 保存パネルです。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタが`NULL`です。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 作成と操作、解放は同じUIスレッドで実行してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_save_panel_show(MochiosSavePanel *panel);
/// 保存パネルで許可するコンテンツタイプを追加します。
///
/// ## Parameters
///
/// * `panel` 保存パネルです。
/// * `data` コンテンツタイプの識別子です。
/// * `length` `data`から読み取るバイト数です。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタまたは長さが正の文字列の先頭が`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_UTF8` 文字列として扱うデータがUTF-8ではありません。
/// * `MOCHIOS_STATUS_INVALID_ARGUMENT` 識別子に`/`がないか、ASCII英数字と`/`、`+`、`-`、`.`、`;`、`=`以外の文字を含みます。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// 入力文字列は指定バイト数を呼び出し中に読み取れるUTF-8とし、長さが0のときだけ`NULL`を指定できます。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// 入力文字列の領域は呼び出し後に保持しません。
///
/// ## Thread Safety
///
/// 作成と操作、解放は同じUIスレッドで実行してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_save_panel_allow_content_type_utf8(MochiosSavePanel *panel, const uint8_t *data, size_t length);
/// ディレクトリと候補名を更新して保存パネルの表示を要求します。
///
/// システムパネルでは絶対パスを使います。
///
/// ## Parameters
///
/// * `panel` 保存パネルです。
/// * `directory_data` 表示先のディレクトリ（空なら指定なし）です。
/// * `directory_length` `directory_data`から読み取るバイト数です。
/// * `name_data` 保存時の候補名です。
/// * `name_length` `name_data`から読み取るバイト数です。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタまたは長さが正の文字列の先頭が`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_UTF8` 文字列として扱うデータがUTF-8ではありません。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// 入力文字列は指定バイト数を呼び出し中に読み取れるUTF-8とし、長さが0のときだけ`NULL`を指定できます。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// 入力文字列の領域は呼び出し後に保持しません。
///
/// ## Thread Safety
///
/// 作成と操作、解放は同じUIスレッドで実行してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_save_panel_show_for_utf8(MochiosSavePanel *panel, const uint8_t *directory_data, size_t directory_length, const uint8_t *name_data, size_t name_length);
/// 保存パネルの表示状態を調べます。
///
/// ## Parameters
///
/// * `panel` 保存パネルです。
///
/// ## Returns
///
/// 表示中は1、非表示または`NULL`なら0です。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 作成と操作、解放は同じUIスレッドで実行してください。
///
/// @since 27.0-dp.1
uint8_t mochios_save_panel_is_visible(const MochiosSavePanel *panel);
/// 保存パネルで選択したパスを消費し、文字列結果に移します。
///
/// 未選択なら値なしです。UTF-8で表せない部分は置換されます。成功後に`mochios_last_result_has_value`で有無を確認し、`mochios_last_result_string_data`と`mochios_last_result_string_length`で読み取ります。
///
/// ## Parameters
///
/// * `panel` 保存パネルです。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタが`NULL`です。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 作成と操作、解放は同じUIスレッドで実行してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_save_panel_take_selection(MochiosSavePanel *panel);
/// 保存パネルのキャンセル通知を読み取り、フラグを解除します。
///
/// ## Parameters
///
/// * `panel` 保存パネルです。
///
/// ## Returns
///
/// 未取得の通知があれば1、なければ0です。
///
/// `NULL`でも0です。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 作成と操作、解放は同じUIスレッドで実行してください。
///
/// @since 27.0-dp.1
uint8_t mochios_save_panel_take_cancelled(MochiosSavePanel *panel);
/// 保存パネルを解放します。
///
/// `NULL`なら何もしません。
///
/// ## Parameters
///
/// * `panel` 保存パネルです。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 呼び出し後は同じハンドルを再利用したり再度解放したりしないでください。
///
/// ## Thread Safety
///
/// 作成と操作、解放は同じUIスレッドで実行してください。
///
/// @since 27.0-dp.1
void mochios_save_panel_destroy(MochiosSavePanel *panel);
/// 復旧用ファイルの保存先を設定します。
///
/// ディレクトリは保存時に作成します。
///
/// ## Parameters
///
/// * `data` 復旧用ディレクトリのパスです。
/// * `length` `data`から読み取るバイト数です。
///
/// ## Returns
///
/// 新しい復旧用ストアへのポインタです。
///
/// 失敗時は`NULL`を返します。`mochios_last_status`で状態を確認してください。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタまたは長さが正の文字列の先頭が`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_UTF8` 文字列として扱うデータがUTF-8ではありません。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// 入力文字列は指定バイト数を呼び出し中に読み取れるUTF-8とし、長さが0のときだけ`NULL`を指定できます。
///
/// ## Ownership
///
/// 入力文字列の領域は呼び出し後に保持しません。
///
/// 返されたハンドルは`mochios_recovery_store_destroy`で一度だけ解放します。
///
/// ## Thread Safety
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
MochiosRecoveryStore *mochios_recovery_store_create_utf8(const uint8_t *data, size_t length);
/// 復旧用の内容と書類情報を一時ファイルに書き込み、同期後に識別子に対応するファイルと置き換えます。
///
/// ## Parameters
///
/// * `store` 復旧用ストアです。
/// * `identifier_data` 英数字（ASCII）と`-`、`_`からなる1～128バイトの識別子です。
/// * `identifier_length` `identifier_data`から読み取るバイト数です。
/// * `original_path_data` 元の書類のパスです。空なら未指定です。パスとコンテンツタイプはそれぞれ16 KiB以内にしてください。
/// * `original_path_length` `original_path_data`から読み取るバイト数です。
/// * `content_type_data` コンテンツタイプの識別子です。
/// * `content_type_length` `content_type_data`から読み取るバイト数です。
/// * `revision` 内容の版を識別する番号です。
/// * `contents_data` 最大64 MiBの復旧用バイト列の先頭です。
/// * `contents_length` `contents_data`から読み取るバイト数です。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタまたは長さが正の文字列の先頭が`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_UTF8` 文字列として扱うデータがUTF-8ではありません。
/// * `MOCHIOS_STATUS_SYSTEM_ERROR` ファイル操作または復旧情報の検証に失敗しました。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// 入力文字列は指定バイト数を呼び出し中に読み取れるUTF-8とし、長さが0のときだけ`NULL`を指定できます。`contents_data`は長さが0でも`NULL`にできません。指定範囲全体を読み取れる単一の領域が必要です。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// 入力文字列の領域は呼び出し後に保持しません。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// 状態や結果は記録したスレッドで取得してください。同じ保存先への変更は呼び出し元で同期してください。
///
/// @since 27.0-dp.1
int32_t mochios_recovery_store_save_utf8(MochiosRecoveryStore *store, const uint8_t *identifier_data, size_t identifier_length, const uint8_t *original_path_data, size_t original_path_length, const uint8_t *content_type_data, size_t content_type_length, uint64_t revision, const uint8_t *contents_data, size_t contents_length);
/// 指定した識別子に対応する復旧用ファイルを読み込みます。
///
/// ## Parameters
///
/// * `store` 復旧用ストアです。
/// * `identifier_data` 英数字（ASCII）と`-`、`_`からなる1～128バイトの識別子です。
/// * `identifier_length` `identifier_data`から読み取るバイト数です。
///
/// ## Returns
///
/// 新しい復旧レコードへのポインタです。
///
/// 対象なしでは`NULL`で状態は成功です。`mochios_last_result_has_value`は取得時だけ1になります。失敗時は`NULL`を返します。`mochios_last_status`で状態を確認してください。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタまたは長さが正の文字列の先頭が`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_UTF8` 文字列として扱うデータがUTF-8ではありません。
/// * `MOCHIOS_STATUS_SYSTEM_ERROR` ファイル操作または復旧情報の検証に失敗しました。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// 入力文字列は指定バイト数を呼び出し中に読み取れるUTF-8とし、長さが0のときだけ`NULL`を指定できます。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// 入力文字列の領域は呼び出し後に保持しません。返されたハンドルは`mochios_recovery_record_destroy`で一度だけ解放します。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
MochiosRecoveryRecord *mochios_recovery_store_load_utf8(MochiosRecoveryStore *store, const uint8_t *identifier_data, size_t identifier_length);
/// 復旧用ファイルを削除します。
///
/// `mochios_last_result_u64`は削除時に1、対象なしまたは失敗時に0です。
///
/// ## Parameters
///
/// * `store` 復旧用ストアです。
/// * `identifier_data` 英数字（ASCII）と`-`、`_`からなる1～128バイトの識別子です。
/// * `identifier_length` `identifier_data`から読み取るバイト数です。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタまたは長さが正の文字列の先頭が`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_UTF8` 文字列として扱うデータがUTF-8ではありません。
/// * `MOCHIOS_STATUS_SYSTEM_ERROR` ファイル操作または復旧情報の検証に失敗しました。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// 入力文字列は指定バイト数を呼び出し中に読み取れるUTF-8とし、長さが0のときだけ`NULL`を指定できます。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// 入力文字列の領域は呼び出し後に保持しません。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// 状態や結果は記録したスレッドで取得してください。同じ保存先への変更は呼び出し元で同期してください。
///
/// @since 27.0-dp.1
int32_t mochios_recovery_store_remove_utf8(MochiosRecoveryStore *store, const uint8_t *identifier_data, size_t identifier_length);
/// 拡張子が`recovery`の項目から識別子を取り出し、昇順で重複を除きます。
///
/// ディレクトリがなければ空の一覧です。
///
/// ## Parameters
///
/// * `store` 復旧用ストアです。
///
/// ## Returns
///
/// 新しい復旧用識別子の一覧へのポインタです。
///
/// 失敗時は`NULL`を返します。`mochios_last_status`で状態を確認してください。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタが`NULL`です。
/// * `MOCHIOS_STATUS_SYSTEM_ERROR` ファイル操作または復旧情報の検証に失敗しました。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// 返されたハンドルは`mochios_recovery_identifiers_destroy`で一度だけ解放します。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
MochiosRecoveryIdentifiers *mochios_recovery_store_identifiers(MochiosRecoveryStore *store);
/// 列挙した復旧用ファイルの識別子を数えます。
///
/// ## Parameters
///
/// * `identifiers` 復旧用識別子の一覧です。
///
/// ## Returns
///
/// 識別子の数です。
///
/// `NULL`では0です。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// @since 27.0-dp.1
size_t mochios_recovery_identifiers_count(const MochiosRecoveryIdentifiers *identifiers);
/// 指定位置の復旧用識別子を文字列結果にコピーします。
///
/// 成功後に`mochios_last_result_has_value`で有無を確認し、`mochios_last_result_string_data`と`mochios_last_result_string_length`で読み取ります。
///
/// ## Parameters
///
/// * `identifiers` 復旧用識別子の一覧です。
/// * `index` 先頭を0とする添字です。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタが`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_ARGUMENT` 添字が要素数以上です。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_recovery_identifiers_get(const MochiosRecoveryIdentifiers *identifiers, size_t index);
/// 復旧用識別子の一覧を解放します。
///
/// `NULL`なら何もしません。
///
/// ## Parameters
///
/// * `identifiers` 復旧用識別子の一覧です。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 呼び出し後は同じハンドルを再利用したり再度解放したりしないでください。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// @since 27.0-dp.1
void mochios_recovery_identifiers_destroy(MochiosRecoveryIdentifiers *identifiers);
/// 復旧用ファイルに記録された識別子を文字列結果にコピーします。
///
/// 成功後に`mochios_last_result_has_value`で有無を確認し、`mochios_last_result_string_data`と`mochios_last_result_string_length`で読み取ります。
///
/// ## Parameters
///
/// * `record` 復旧レコードです。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタが`NULL`です。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_recovery_record_identifier(const MochiosRecoveryRecord *record);
/// 元の書類のパスを文字列結果に設定します。
///
/// 未指定またはUTF-8で表せない場合は値なしになります。成功後に`mochios_last_result_has_value`で有無を確認し、`mochios_last_result_string_data`と`mochios_last_result_string_length`で読み取ります。
///
/// ## Parameters
///
/// * `record` 復旧レコードです。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタが`NULL`です。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_recovery_record_original_path(const MochiosRecoveryRecord *record);
/// 復旧用データのコンテンツタイプを文字列結果にコピーします。
///
/// 成功後に`mochios_last_result_has_value`で有無を確認し、`mochios_last_result_string_data`と`mochios_last_result_string_length`で読み取ります。
///
/// ## Parameters
///
/// * `record` 復旧レコードです。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタが`NULL`です。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_recovery_record_content_type(const MochiosRecoveryRecord *record);
/// 復旧用データを保存した時点のリビジョンを調べます。
///
/// ## Parameters
///
/// * `record` 復旧レコードです。
///
/// ## Returns
///
/// 保存された番号です。
///
/// `NULL`では0です。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// @since 27.0-dp.1
uint64_t mochios_recovery_record_revision(const MochiosRecoveryRecord *record);
/// 復旧用のバイト列をUTF-8として検証し、文字列結果にコピーします。
///
/// 成功後に`mochios_last_result_has_value`で有無を確認し、`mochios_last_result_string_data`と`mochios_last_result_string_length`で読み取ります。
///
/// ## Parameters
///
/// * `record` 復旧レコードです。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタが`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_UTF8` 文字列として扱うデータがUTF-8ではありません。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_recovery_record_text_contents(const MochiosRecoveryRecord *record);
/// 復旧レコードを解放します。
///
/// `NULL`なら何もしません。
///
/// ## Parameters
///
/// * `record` 復旧レコードです。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 呼び出し後は同じハンドルを再利用したり再度解放したりしないでください。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// @since 27.0-dp.1
void mochios_recovery_record_destroy(MochiosRecoveryRecord *record);
/// 復旧用ストアを解放します。
///
/// `NULL`なら何もしません。
///
/// ## Parameters
///
/// * `store` 復旧用ストアです。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 呼び出し後は同じハンドルを再利用したり再度解放したりしないでください。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// @since 27.0-dp.1
void mochios_recovery_store_destroy(MochiosRecoveryStore *store);
/// セッションの保存先ファイルを設定します。
///
/// この時点では読み書きしません。
///
/// ## Parameters
///
/// * `data` セッションファイルのパスです。
/// * `length` `data`から読み取るバイト数です。
///
/// ## Returns
///
/// 新しいセッションストアへのポインタです。
///
/// 失敗時は`NULL`を返します。`mochios_last_status`で状態を確認してください。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタまたは長さが正の文字列の先頭が`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_UTF8` 文字列として扱うデータがUTF-8ではありません。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// 入力文字列は指定バイト数を呼び出し中に読み取れるUTF-8とし、長さが0のときだけ`NULL`を指定できます。
///
/// ## Ownership
///
/// 入力文字列の領域は呼び出し後に保持しません。
///
/// 返されたハンドルは`mochios_session_store_destroy`で一度だけ解放します。
///
/// ## Thread Safety
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
MochiosSessionStore *mochios_session_store_create_utf8(const uint8_t *data, size_t length);
/// 復元対象のウィンドウを含まないセッションを作成します。
///
/// ## Returns
///
/// 新しいセッションへのポインタです。
///
/// 失敗時は`NULL`を返します。`mochios_last_status`で状態を確認してください。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Ownership
///
/// 返されたハンドルは`mochios_application_session_destroy`で一度だけ解放します。
///
/// ## Thread Safety
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
MochiosApplicationSession *mochios_application_session_create(void);
/// 書類とウィンドウの復元情報を末尾に追加します。
///
/// 識別子の重複や座標の妥当性は保存時に検査します。
///
/// ## Parameters
///
/// * `session` セッションです。
/// * `identifier_data` 英数字（ASCII）と`-`、`_`からなる1～128バイトの識別子です。
/// * `identifier_length` `identifier_data`から読み取るバイト数です。
/// * `path_data` 書類のパス（空なら未指定）です。
/// * `path_length` `path_data`から読み取るバイト数です。
/// * `recovery_data` 英数字（ASCII）と`-`、`_`からなる1～128バイトの識別子（空なら復旧情報なし）です。
/// * `recovery_length` `recovery_data`から読み取るバイト数です。
/// * `has_frame` 位置とサイズを記録する場合は非ゼロ、無視する場合は0です。
/// * `x` 論理ピクセル単位の有限な横座標です。
/// * `y` 論理ピクセル単位の有限な縦座標です。
/// * `width` 論理ピクセル単位の正の有限な幅です。
/// * `height` 論理ピクセル単位の正の有限な高さです。
/// * `maximized` 最大化状態なら非ゼロ、通常は0です。
/// * `fullscreen` 全画面表示なら非ゼロ、それ以外は0です。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタまたは長さが正の文字列の先頭が`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_UTF8` 文字列として扱うデータがUTF-8ではありません。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// 入力文字列は指定バイト数を呼び出し中に読み取れるUTF-8とし、長さが0のときだけ`NULL`を指定できます。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// 入力文字列の領域は呼び出し後に保持しません。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_application_session_add_window_utf8(MochiosApplicationSession *session, const uint8_t *identifier_data, size_t identifier_length, const uint8_t *path_data, size_t path_length, const uint8_t *recovery_data, size_t recovery_length, uint8_t has_frame, float x, float y, float width, float height, uint8_t maximized, uint8_t fullscreen);
/// 復元情報を検証してセッションファイルに保存します。
///
/// ウィンドウは最大256個で、識別子は重複できません。各文字列は最大16 KiBです。
///
/// ## Parameters
///
/// * `store` セッションストアです。
/// * `session` セッションです。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタが`NULL`です。
/// * `MOCHIOS_STATUS_SYSTEM_ERROR` 入出力またはセッション形式の検証に失敗しました。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// 状態や結果は記録したスレッドで取得してください。同じ保存先への変更は呼び出し元で同期してください。
///
/// @since 27.0-dp.1
int32_t mochios_session_store_save(MochiosSessionStore *store, const MochiosApplicationSession *session);
/// 保存済みのセッションを読み取り、復元情報を検証します。
///
/// ウィンドウはまだ開きません。
///
/// ## Parameters
///
/// * `store` セッションストアです。
///
/// ## Returns
///
/// 新しいセッションへのポインタです。
///
/// 対象なしでは`NULL`で状態は成功です。`mochios_last_result_has_value`は取得時だけ1になります。失敗時は`NULL`を返します。`mochios_last_status`で状態を確認してください。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタが`NULL`です。
/// * `MOCHIOS_STATUS_SYSTEM_ERROR` 入出力またはセッション形式の検証に失敗しました。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// 返されたハンドルは`mochios_application_session_destroy`で一度だけ解放します。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
MochiosApplicationSession *mochios_session_store_load(MochiosSessionStore *store);
/// 復元対象のウィンドウを数えます。
///
/// ## Parameters
///
/// * `session` セッションです。
///
/// ## Returns
///
/// 登録数です。
///
/// `NULL`では0です。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// @since 27.0-dp.1
size_t mochios_application_session_window_count(const MochiosApplicationSession *session);
/// 指定したウィンドウの復元用識別子を文字列結果にコピーします。
///
/// 成功後に`mochios_last_result_has_value`で有無を確認し、`mochios_last_result_string_data`と`mochios_last_result_string_length`で読み取ります。
///
/// ## Parameters
///
/// * `session` セッションです。
/// * `index` 先頭を0とする添字です。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタが`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_ARGUMENT` 添字が要素数以上です。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_application_session_window_identifier(const MochiosApplicationSession *session, size_t index);
/// 書類のパスを文字列結果に設定します。
///
/// 未指定またはUTF-8で表せない場合は値なしです。成功後に`mochios_last_result_has_value`で有無を確認し、`mochios_last_result_string_data`と`mochios_last_result_string_length`で読み取ります。
///
/// ## Parameters
///
/// * `session` セッションです。
/// * `index` 先頭を0とする添字です。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタが`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_ARGUMENT` 添字が要素数以上です。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_application_session_window_path(const MochiosApplicationSession *session, size_t index);
/// 復旧用ファイルの識別子を文字列結果に設定します。
///
/// 未指定なら値なしです。成功後に`mochios_last_result_has_value`で有無を確認し、`mochios_last_result_string_data`と`mochios_last_result_string_length`で読み取ります。
///
/// ## Parameters
///
/// * `session` セッションです。
/// * `index` 先頭を0とする添字です。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタが`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_ARGUMENT` 添字が要素数以上です。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_application_session_window_recovery_identifier(const MochiosApplicationSession *session, size_t index);
/// 復元するウィンドウの位置とサイズの記録を調べます。
///
/// ## Parameters
///
/// * `session` セッションです。
/// * `index` 先頭を0とする添字です。
///
/// ## Returns
///
/// 該当すれば1、それ以外は0です。
///
/// `NULL`や範囲外の添字では0です。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// @since 27.0-dp.1
uint8_t mochios_application_session_window_has_frame(const MochiosApplicationSession *session, size_t index);
/// 復元するウィンドウの横位置を調べます。
///
/// ## Parameters
///
/// * `session` セッションです。
/// * `index` 先頭を0とする添字です。
///
/// ## Returns
///
/// 論理ピクセル単位の値です。
///
/// 位置とサイズが未記録の場合も含め、`NULL`や範囲外の添字では0です。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// @since 27.0-dp.1
float mochios_application_session_window_x(const MochiosApplicationSession *session, size_t index);
/// 復元するウィンドウの縦位置を調べます。
///
/// ## Parameters
///
/// * `session` セッションです。
/// * `index` 先頭を0とする添字です。
///
/// ## Returns
///
/// 論理ピクセル単位の値です。
///
/// 位置とサイズが未記録の場合も含め、`NULL`や範囲外の添字では0です。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// @since 27.0-dp.1
float mochios_application_session_window_y(const MochiosApplicationSession *session, size_t index);
/// 復元するウィンドウの幅を調べます。
///
/// ## Parameters
///
/// * `session` セッションです。
/// * `index` 先頭を0とする添字です。
///
/// ## Returns
///
/// 論理ピクセル単位の値です。
///
/// 位置とサイズが未記録の場合も含め、`NULL`や範囲外の添字では0です。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// @since 27.0-dp.1
float mochios_application_session_window_width(const MochiosApplicationSession *session, size_t index);
/// 復元するウィンドウの高さを調べます。
///
/// ## Parameters
///
/// * `session` セッションです。
/// * `index` 先頭を0とする添字です。
///
/// ## Returns
///
/// 論理ピクセル単位の値です。
///
/// 位置とサイズが未記録の場合も含め、`NULL`や範囲外の添字では0です。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// @since 27.0-dp.1
float mochios_application_session_window_height(const MochiosApplicationSession *session, size_t index);
/// 復元するウィンドウの最大化を調べます。
///
/// ## Parameters
///
/// * `session` セッションです。
/// * `index` 先頭を0とする添字です。
///
/// ## Returns
///
/// 該当すれば1、それ以外は0です。
///
/// `NULL`や範囲外の添字では0です。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// @since 27.0-dp.1
uint8_t mochios_application_session_window_maximized(const MochiosApplicationSession *session, size_t index);
/// 復元するウィンドウの全画面表示を調べます。
///
/// ## Parameters
///
/// * `session` セッションです。
/// * `index` 先頭を0とする添字です。
///
/// ## Returns
///
/// 該当すれば1、それ以外は0です。
///
/// `NULL`や範囲外の添字では0です。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// @since 27.0-dp.1
uint8_t mochios_application_session_window_fullscreen(const MochiosApplicationSession *session, size_t index);
/// セッションファイルを削除します。
///
/// `mochios_last_result_u64`は削除時に1、対象なしまたは失敗時に0です。
///
/// ## Parameters
///
/// * `store` セッションストアです。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタが`NULL`です。
/// * `MOCHIOS_STATUS_SYSTEM_ERROR` 入出力またはセッション形式の検証に失敗しました。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// 状態や結果は記録したスレッドで取得してください。同じ保存先への変更は呼び出し元で同期してください。
///
/// @since 27.0-dp.1
int32_t mochios_session_store_clear(MochiosSessionStore *store);
/// セッションを解放します。
///
/// `NULL`なら何もしません。
///
/// ## Parameters
///
/// * `session` セッションです。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 呼び出し後は同じハンドルを再利用したり再度解放したりしないでください。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// @since 27.0-dp.1
void mochios_application_session_destroy(MochiosApplicationSession *session);
/// セッションストアを解放します。
///
/// `NULL`なら何もしません。
///
/// ## Parameters
///
/// * `store` セッションストアです。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 呼び出し後は同じハンドルを再利用したり再度解放したりしないでください。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// @since 27.0-dp.1
void mochios_session_store_destroy(MochiosSessionStore *store);
/// 確定済みグループを最大100件保持する空の操作履歴を作成します。
///
/// ## Returns
///
/// 新しい履歴マネージャーへのポインタです。
///
/// 失敗時は`NULL`を返します。`mochios_last_status`で状態を確認してください。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Ownership
///
/// 返されたハンドルは`mochios_undo_manager_destroy`で一度だけ解放します。
///
/// ## Thread Safety
///
/// 作成と操作、解放は同じUIスレッドで実行してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
MochiosUndoManager *mochios_undo_manager_create(void);
/// 複数の操作を一度に取り消すグループを開始します。
///
/// 入れ子の操作は最も外側のグループにまとまります。
///
/// ## Parameters
///
/// * `manager` 履歴マネージャーです。
/// * `name_data` グループの名前です。
/// * `name_length` `name_data`から読み取るバイト数です。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタまたは長さが正の文字列の先頭が`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_UTF8` 文字列として扱うデータがUTF-8ではありません。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// 入力文字列は指定バイト数を呼び出し中に読み取れるUTF-8とし、長さが0のときだけ`NULL`を指定できます。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// 入力文字列の領域は呼び出し後に保持しません。
///
/// ## Thread Safety
///
/// 作成と操作、解放は同じUIスレッドで実行してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_undo_manager_begin_group_utf8(MochiosUndoManager *manager, const uint8_t *name_data, size_t name_length);
/// グループの階層を一つ閉じ、最外層で空でない履歴を確定します。
///
/// `mochios_last_result_u64`は閉じた場合に1、開いていなければ0です。
///
/// ## Parameters
///
/// * `manager` 履歴マネージャーです。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタが`NULL`です。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 作成と操作、解放は同じUIスレッドで実行してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_undo_manager_end_group(MochiosUndoManager *manager);
/// 開いているグループの名前を変更します。
///
/// グループがなければ変更しません。
///
/// ## Parameters
///
/// * `manager` 履歴マネージャーです。
/// * `name_data` グループの名前です。
/// * `name_length` `name_data`から読み取るバイト数です。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタまたは長さが正の文字列の先頭が`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_UTF8` 文字列として扱うデータがUTF-8ではありません。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// 入力文字列は指定バイト数を呼び出し中に読み取れるUTF-8とし、長さが0のときだけ`NULL`を指定できます。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// 入力文字列の領域は呼び出し後に保持しません。
///
/// ## Thread Safety
///
/// 作成と操作、解放は同じUIスレッドで実行してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_undo_manager_set_action_name_utf8(MochiosUndoManager *manager, const uint8_t *name_data, size_t name_length);
/// 逆向きの操作番号を対にして登録し、やり直し履歴を消去します。
///
/// グループ外では単独の履歴になります。記録停止中や履歴再生中は登録しません。
///
/// ## Parameters
///
/// * `manager` 履歴マネージャーです。
/// * `name_data` グループ外で登録する操作の名前です。
/// * `name_length` `name_data`から読み取るバイト数です。
/// * `undo_action` 取り消し時に発行する操作番号です。
/// * `redo_action` やり直し時に発行する操作番号です。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタまたは長さが正の文字列の先頭が`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_UTF8` 文字列として扱うデータがUTF-8ではありません。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// 入力文字列は指定バイト数を呼び出し中に読み取れるUTF-8とし、長さが0のときだけ`NULL`を指定できます。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// 入力文字列の領域は呼び出し後に保持しません。
///
/// ## Thread Safety
///
/// 作成と操作、解放は同じUIスレッドで実行してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_undo_manager_register_utf8(MochiosUndoManager *manager, const uint8_t *name_data, size_t name_length, uint64_t undo_action, uint64_t redo_action);
/// 取り消しの対象があるか調べます。
///
/// ## Parameters
///
/// * `manager` 履歴マネージャーです。
///
/// ## Returns
///
/// 履歴があれば1、なければ0です。
///
/// `NULL`でも0です。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 作成と操作、解放は同じUIスレッドで実行してください。
///
/// @since 27.0-dp.1
uint8_t mochios_undo_manager_can_undo(const MochiosUndoManager *manager);
/// やり直しの対象があるか調べます。
///
/// ## Parameters
///
/// * `manager` 履歴マネージャーです。
///
/// ## Returns
///
/// 履歴があれば1、なければ0です。
///
/// `NULL`でも0です。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 作成と操作、解放は同じUIスレッドで実行してください。
///
/// @since 27.0-dp.1
uint8_t mochios_undo_manager_can_redo(const MochiosUndoManager *manager);
/// 次の取り消し対象の名前を文字列結果に設定します。
///
/// 対象がなければ値なしです。成功後に`mochios_last_result_has_value`で有無を確認し、`mochios_last_result_string_data`と`mochios_last_result_string_length`で読み取ります。
///
/// ## Parameters
///
/// * `manager` 履歴マネージャーです。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタが`NULL`です。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 作成と操作、解放は同じUIスレッドで実行してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_undo_manager_undo_action_name(const MochiosUndoManager *manager);
/// 次のやり直し対象の名前を文字列結果に設定します。
///
/// 対象がなければ値なしです。成功後に`mochios_last_result_has_value`で有無を確認し、`mochios_last_result_string_data`と`mochios_last_result_string_length`で読み取ります。
///
/// ## Parameters
///
/// * `manager` 履歴マネージャーです。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタが`NULL`です。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 作成と操作、解放は同じUIスレッドで実行してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_undo_manager_redo_action_name(const MochiosUndoManager *manager);
/// 取り消し対象のグループから登録と逆の順に操作番号を発行します。
///
/// `mochios_last_result_u64`は実行時に1、履歴がなければ0です。`mochios_undo_manager_take_action`で番号を取り出してください。
///
/// ## Parameters
///
/// * `manager` 履歴マネージャーです。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタが`NULL`です。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 作成と操作、解放は同じUIスレッドで実行してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_undo_manager_undo(MochiosUndoManager *manager);
/// やり直し対象のグループから登録順に操作番号を発行します。
///
/// `mochios_last_result_u64`は実行時に1、履歴がなければ0です。`mochios_undo_manager_take_action`で番号を取り出してください。
///
/// ## Parameters
///
/// * `manager` 履歴マネージャーです。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタが`NULL`です。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 作成と操作、解放は同じUIスレッドで実行してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_undo_manager_redo(MochiosUndoManager *manager);
/// 確定済みの履歴と編集中のグループを消去します。
///
/// すでに発行された操作番号は残ります。
///
/// ## Parameters
///
/// * `manager` 履歴マネージャーです。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタが`NULL`です。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 作成と操作、解放は同じUIスレッドで実行してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_undo_manager_remove_all(MochiosUndoManager *manager);
/// 取り消し履歴の上限を変更し、超過した古いグループを削除します。
///
/// ## Parameters
///
/// * `manager` 履歴マネージャーです。
/// * `levels` 保持するグループ数（0で履歴を消去し記録を停止）です。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタが`NULL`です。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 作成と操作、解放は同じUIスレッドで実行してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_undo_manager_set_levels(MochiosUndoManager *manager, size_t levels);
/// まだ閉じていないグループの深さを調べます。
///
/// ## Parameters
///
/// * `manager` 履歴マネージャーです。
///
/// ## Returns
///
/// 入れ子の階層数です。
///
/// `NULL`では0です。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 作成と操作、解放は同じUIスレッドで実行してください。
///
/// @since 27.0-dp.1
size_t mochios_undo_manager_grouping_level(const MochiosUndoManager *manager);
/// 最も早く発行された操作番号を取り出して`mochios_last_result_u64`に記録します。
///
/// 空の場合も0になるため`mochios_last_result_has_value`で区別します。
///
/// ## Parameters
///
/// * `manager` 履歴マネージャーです。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタが`NULL`です。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 作成と操作、解放は同じUIスレッドで実行してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_undo_manager_take_action(MochiosUndoManager *manager);
/// 履歴マネージャーを解放します。
///
/// `NULL`なら何もしません。
///
/// ## Parameters
///
/// * `manager` 履歴マネージャーです。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 呼び出し後は同じハンドルを再利用したり再度解放したりしないでください。
///
/// ## Thread Safety
///
/// 作成と操作、解放は同じUIスレッドで実行してください。
///
/// @since 27.0-dp.1
void mochios_undo_manager_destroy(MochiosUndoManager *manager);
/// 書類情報をコピーし、現在と保存済みのリビジョンが等しい状態で管理を開始します。
///
/// ## Parameters
///
/// * `display_name_data` 空でない書類の表示名です。
/// * `display_name_length` `display_name_data`から読み取るバイト数です。
/// * `path_data` 書類のパス（空なら未指定）です。
/// * `path_length` `path_data`から読み取るバイト数です。
/// * `file_type_data` 空でないファイル種別です。
/// * `file_type_length` `file_type_data`から読み取るバイト数です。
/// * `encoding_data` 空でない文字エンコーディング名です。
/// * `encoding_length` `encoding_data`から読み取るバイト数です。
/// * `writable` 上書き可能なら非ゼロ、それ以外は0です。
/// * `revision` 内容の版を識別する番号です。
///
/// ## Returns
///
/// 新しい書類コントローラーへのポインタです。
///
/// 失敗時は`NULL`を返します。`mochios_last_status`で状態を確認してください。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタまたは長さが正の文字列の先頭が`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_UTF8` 文字列として扱うデータがUTF-8ではありません。
/// * `MOCHIOS_STATUS_INVALID_ARGUMENT` 表示名、ファイル種別、文字エンコーディング名のいずれかが空です。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// 入力文字列は指定バイト数を呼び出し中に読み取れるUTF-8とし、長さが0のときだけ`NULL`を指定できます。
///
/// ## Ownership
///
/// 入力文字列の領域は呼び出し後に保持しません。
///
/// 返されたハンドルは`mochios_document_controller_destroy`で一度だけ解放します。
///
/// ## Thread Safety
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
MochiosDocumentController *mochios_document_controller_create_utf8(const uint8_t *display_name_data, size_t display_name_length, const uint8_t *path_data, size_t path_length, const uint8_t *file_type_data, size_t file_type_length, const uint8_t *encoding_data, size_t encoding_length, uint8_t writable, uint64_t revision);
/// 現在のリビジョンだけを更新し、保存済みの番号を維持します。
///
/// ## Parameters
///
/// * `controller` 書類コントローラーです。
/// * `revision` 内容の版を識別する番号です。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタが`NULL`です。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_document_controller_set_revision(MochiosDocumentController *controller, uint64_t revision);
/// 現在のリビジョンを保存済みの番号と比較します。
///
/// ## Parameters
///
/// * `controller` 書類コントローラーです。
///
/// ## Returns
///
/// 異なる場合は1、同じ場合や`NULL`では0です。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// @since 27.0-dp.1
uint8_t mochios_document_controller_is_edited(const MochiosDocumentController *controller);
/// 書類を開く要求をキューに追加します。
///
/// 読み込みは呼び出し元が担当します。
///
/// ## Parameters
///
/// * `controller` 書類コントローラーです。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタが`NULL`です。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_document_controller_open(MochiosDocumentController *controller);
/// パスがあり書き込み可能なら上書き保存、それ以外なら別名保存を要求キューに追加します。
///
/// ## Parameters
///
/// * `controller` 書類コントローラーです。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタが`NULL`です。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_document_controller_save(MochiosDocumentController *controller);
/// 別名保存の要求をキューに追加します。
///
/// この時点では保存先を変更しません。
///
/// ## Parameters
///
/// * `controller` 書類コントローラーです。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタが`NULL`です。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_document_controller_save_as(MochiosDocumentController *controller);
/// 保存済みの状態に戻す要求をキューに追加します。
///
/// リビジョンは変更しません。
///
/// ## Parameters
///
/// * `controller` 書類コントローラーです。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタが`NULL`です。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_document_controller_revert(MochiosDocumentController *controller);
/// 未編集なら`mochios_last_result_u64`に1を設定します。
///
/// 編集済みなら0を設定し、閉じる要求をキューに追加します。
///
/// ## Parameters
///
/// * `controller` 書類コントローラーです。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタが`NULL`です。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_document_controller_request_close(MochiosDocumentController *controller);
/// 最古の要求を取り出して`mochios_last_result_u64`に設定します。
///
/// 開く操作は1、保存は2、別名保存は3、復元は4、閉じる操作は5です。空なら0で`mochios_last_result_has_value`も0になります。
///
/// ## Parameters
///
/// * `controller` 書類コントローラーです。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタが`NULL`です。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_document_controller_take_action(MochiosDocumentController *controller);
/// 完了した操作の書類情報を反映し、現在と保存済みのリビジョンをそろえてエラー表示用の状態を消去します。
///
/// ## Parameters
///
/// * `controller` 書類コントローラーです。
/// * `display_name_data` 空でない書類の表示名です。
/// * `display_name_length` `display_name_data`から読み取るバイト数です。
/// * `path_data` 書類のパス（空なら未指定）です。
/// * `path_length` `path_data`から読み取るバイト数です。
/// * `file_type_data` 空でないファイル種別です。
/// * `file_type_length` `file_type_data`から読み取るバイト数です。
/// * `encoding_data` 空でない文字エンコーディング名です。
/// * `encoding_length` `encoding_data`から読み取るバイト数です。
/// * `writable` 上書き可能なら非ゼロ、それ以外は0です。
/// * `revision` 内容の版を識別する番号です。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタまたは長さが正の文字列の先頭が`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_UTF8` 文字列として扱うデータがUTF-8ではありません。
/// * `MOCHIOS_STATUS_INVALID_ARGUMENT` 表示名、ファイル種別、文字エンコーディング名のいずれかが空です。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// 入力文字列は指定バイト数を呼び出し中に読み取れるUTF-8とし、長さが0のときだけ`NULL`を指定できます。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// 入力文字列の領域は呼び出し後に保持しません。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_document_controller_complete_utf8(MochiosDocumentController *controller, const uint8_t *display_name_data, size_t display_name_length, const uint8_t *path_data, size_t path_length, const uint8_t *file_type_data, size_t file_type_length, const uint8_t *encoding_data, size_t encoding_length, uint8_t writable, uint64_t revision);
/// リビジョンを変更せずに操作失敗のメッセージを記録します。
///
/// ## Parameters
///
/// * `controller` 書類コントローラーです。
/// * `message_data` 表示するエラーメッセージです。
/// * `message_length` `message_data`から読み取るバイト数です。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタまたは長さが正の文字列の先頭が`NULL`です。
/// * `MOCHIOS_STATUS_INVALID_UTF8` 文字列として扱うデータがUTF-8ではありません。
/// * `MOCHIOS_STATUS_INVALID_ARGUMENT` メッセージが空です。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// 入力文字列は指定バイト数を呼び出し中に読み取れるUTF-8とし、長さが0のときだけ`NULL`を指定できます。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// 入力文字列の領域は呼び出し後に保持しません。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_document_controller_fail_utf8(MochiosDocumentController *controller, const uint8_t *message_data, size_t message_length);
/// 書類の表示名を文字列結果にコピーします。
///
/// 成功後に`mochios_last_result_has_value`で有無を確認し、`mochios_last_result_string_data`と`mochios_last_result_string_length`で読み取ります。
///
/// ## Parameters
///
/// * `controller` 書類コントローラーです。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタが`NULL`です。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_document_controller_display_name(const MochiosDocumentController *controller);
/// 書類の保存先パスを文字列結果にコピーします。
///
/// 未設定なら値なしです。成功後に`mochios_last_result_has_value`で有無を確認し、`mochios_last_result_string_data`と`mochios_last_result_string_length`で読み取ります。
///
/// ## Parameters
///
/// * `controller` 書類コントローラーです。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタが`NULL`です。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_document_controller_path(const MochiosDocumentController *controller);
/// 書類のファイルの種類を文字列結果にコピーします。
///
/// 成功後に`mochios_last_result_has_value`で有無を確認し、`mochios_last_result_string_data`と`mochios_last_result_string_length`で読み取ります。
///
/// ## Parameters
///
/// * `controller` 書類コントローラーです。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタが`NULL`です。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_document_controller_file_type(const MochiosDocumentController *controller);
/// 書類の文字エンコーディングを文字列結果にコピーします。
///
/// 成功後に`mochios_last_result_has_value`で有無を確認し、`mochios_last_result_string_data`と`mochios_last_result_string_length`で読み取ります。
///
/// ## Parameters
///
/// * `controller` 書類コントローラーです。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタが`NULL`です。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_document_controller_encoding(const MochiosDocumentController *controller);
/// 書類の操作失敗時のメッセージを文字列結果にコピーします。
///
/// 未設定なら値なしです。成功後に`mochios_last_result_has_value`で有無を確認し、`mochios_last_result_string_data`と`mochios_last_result_string_length`で読み取ります。
///
/// ## Parameters
///
/// * `controller` 書類コントローラーです。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタが`NULL`です。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_document_controller_status(const MochiosDocumentController *controller);
/// 記録された失敗メッセージを消去します。
///
/// ## Parameters
///
/// * `controller` 書類コントローラーです。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_NULL_POINTER` 必須のポインタが`NULL`です。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 入力ハンドルの所有権は呼び出し元に残ります。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_document_controller_clear_status(MochiosDocumentController *controller);
/// 書類コントローラーを解放します。
///
/// `NULL`なら何もしません。
///
/// ## Parameters
///
/// * `controller` 書類コントローラーです。
///
/// ## Safety
///
/// `NULL`以外には対応する型の未解放のハンドルを指定してください。
///
/// ## Ownership
///
/// 呼び出し後は同じハンドルを再利用したり再度解放したりしないでください。
///
/// ## Thread Safety
///
/// 同じハンドルの操作と解放は直列化してください。
///
/// @since 27.0-dp.1
void mochios_document_controller_destroy(MochiosDocumentController *controller);
/// アプリケーション全体の終了を要求します。
///
/// 終了確認で拒否された要求は自動で再試行しません。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// 要求が成功しても、終了やウィンドウを閉じる処理が完了したとは限りません。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_UNSUPPORTED_PLATFORM` UI機能が無効です。この場合は通常の状態記録を更新しません。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Thread Safety
///
/// UIスレッドから要求してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_application_request_exit(void);
/// 通常の書類確認を経てキーウィンドウを閉じるよう要求します。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// 要求が成功しても、終了やウィンドウを閉じる処理が完了したとは限りません。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_UNSUPPORTED_PLATFORM` UI機能が無効です。この場合は通常の状態記録を更新しません。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Thread Safety
///
/// UIスレッドから要求してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_application_request_close_key_window(void);
/// `mochios_application_request_exit`と同じ終了確認を経てアプリケーションの終了を要求します。
///
/// ## Returns
///
/// 成功時は`MOCHIOS_STATUS_OK`、失敗時は状態コードです。
///
/// 要求が成功しても、終了やウィンドウを閉じる処理が完了したとは限りません。
///
/// ## Errors
///
/// * `MOCHIOS_STATUS_UNSUPPORTED_PLATFORM` UI機能が無効です。この場合は通常の状態記録を更新しません。
/// * `MOCHIOS_STATUS_PANIC` 処理中にRustのパニックを捕捉しました。
///
/// ## Thread Safety
///
/// UIスレッドから要求してください。
///
/// 状態や結果は記録したスレッドで取得してください。
///
/// @since 27.0-dp.1
int32_t mochios_application_request_quit(void);

#ifdef __cplusplus
}
#endif

#endif
