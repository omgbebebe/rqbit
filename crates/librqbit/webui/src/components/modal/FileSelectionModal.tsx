import { useContext, useEffect, useMemo, useState } from "react";
import {
  AddTorrentResponse,
  AddTorrentOptions,
  OutputFoldersResponse,
} from "../../api-types";
import { APIContext } from "../../context";
import { ErrorComponent } from "../ErrorComponent";
import { ErrorWithLabel } from "../../rqbit-web";
import { Spinner } from "../Spinner";
import { Modal } from "./Modal";
import { ModalBody } from "./ModalBody";
import { ModalFooter } from "./ModalFooter";
import { Button } from "../buttons/Button";
import { Fieldset } from "../forms/Fieldset";
import { FormInput } from "../forms/FormInput";
import { Form } from "../forms/Form";
import { FileListInput } from "../FileListInput";
import { DirectoryPickerModal } from "./DirectoryPickerModal";
import { useTorrentStore } from "../../stores/torrentStore";

export const FileSelectionModal = (props: {
  onHide: () => void;
  listTorrentResponse: AddTorrentResponse | null;
  listTorrentError: ErrorWithLabel | null;
  listTorrentLoading: boolean;
  data: string | File;
}) => {
  let {
    onHide,
    listTorrentResponse,
    listTorrentError,
    listTorrentLoading,
    data,
  } = props;

  const [selectedFiles, setSelectedFiles] = useState<Set<number>>(new Set());
  const [uploading, setUploading] = useState(false);
  const [uploadError, setUploadError] = useState<ErrorWithLabel | null>(null);
  const [unpopularTorrent, setUnpopularTorrent] = useState(false);
  const [outputFolder, setOutputFolder] = useState<string>("");
  const [outputFolders, setOutputFolders] =
    useState<OutputFoldersResponse | null>(null);
  const [pickerOpen, setPickerOpen] = useState(false);
  const refreshTorrents = useTorrentStore((state) => state.refreshTorrents);
  const API = useContext(APIContext);

  useEffect(() => {
    API.getOutputFolders().then(setOutputFolders, () => setOutputFolders(null));
  }, []);

  const folders = outputFolders?.folders ?? [];

  const nameSubfolder = useMemo(() => {
    const details = listTorrentResponse?.details;
    if (!details) {
      return "";
    }
    const nonPadding = details.files.filter((f) => !f.attributes.padding);
    return nonPadding.length > 1 && details.name ? details.name : "";
  }, [listTorrentResponse]);

  const selectedBase = useMemo(() => {
    if (folders.length === 0) {
      return "";
    }
    const byLongestPrefix = folders
      .filter((f) => outputFolder.startsWith(f.path))
      .sort((a, b) => b.path.length - a.path.length)[0];
    return (
      byLongestPrefix?.path ??
      folders.find((f) => f.path === outputFolders?.default)?.path ??
      folders[0].path
    );
  }, [folders, outputFolder, outputFolders]);

  const selectBase = (base: string) => {
    setOutputFolder(nameSubfolder ? `${base}/${nameSubfolder}` : base);
  };

  useEffect(() => {
    setSelectedFiles(
      new Set(
        listTorrentResponse?.details.files.flatMap((file, idx) => {
          if (file.attributes.padding) {
            return [];
          } else {
            return [idx];
          }
        }),
      ),
    );
    setOutputFolder(listTorrentResponse?.output_folder || "");
  }, [listTorrentResponse]);

  const clear = () => {
    onHide();
    setSelectedFiles(new Set());
    setUploadError(null);
    setUploading(false);
  };

  const handleUpload = async () => {
    if (!listTorrentResponse) {
      return;
    }
    setUploading(true);
    let initialPeers = listTorrentResponse.seen_peers
      ? listTorrentResponse.seen_peers.slice(0, 32)
      : null;

    // When all non-padding files are selected, omit only_files entirely.
    // Sending every file index in the query string causes 414 URI Too Long
    // on torrents with thousands of files (see #366).
    const allNonPaddingFiles = new Set(
      listTorrentResponse.details.files.flatMap((file, idx) =>
        file.attributes.padding ? [] : [idx],
      ),
    );
    const allSelected =
      selectedFiles.size === allNonPaddingFiles.size &&
      [...selectedFiles].every((f) => allNonPaddingFiles.has(f));

    let opts: AddTorrentOptions = {
      overwrite: true,
      only_files: allSelected ? undefined : Array.from(selectedFiles),
      initial_peers: initialPeers,
      output_folder: outputFolder,
    };
    if (unpopularTorrent) {
      opts.peer_opts = {
        connect_timeout: 20,
        read_write_timeout: 60,
      };
    }
    API.uploadTorrent(data, opts)
      .then(
        () => {
          onHide();
          refreshTorrents();
        },
        (e) => {
          setUploadError({ text: "Error starting torrent", details: e });
        },
      )
      .finally(() => setUploading(false));
  };

  const getBody = () => {
    if (listTorrentLoading) {
      return <Spinner label="Loading torrent contents" />;
    } else if (listTorrentError) {
      return <ErrorComponent error={listTorrentError}></ErrorComponent>;
    } else if (listTorrentResponse) {
      return (
        <Form>
          {folders.length === 0 ? (
            <FormInput
              label="Output folder"
              name="output_folder"
              inputType="text"
              value={outputFolder}
              onChange={(e) => setOutputFolder(e.target.value)}
            />
          ) : (
            <div className="flex flex-col gap-2 mb-2">
              <label htmlFor="output_folder_base">Output folder</label>
              <div className="flex gap-2">
                <select
                  id="output_folder_base"
                  className="block grow border border-divider rounded bg-transparent py-1.5 pl-2 focus:ring-0 focus:border-primary sm:leading-6"
                  value={selectedBase}
                  onChange={(e) => selectBase(e.target.value)}
                >
                  {folders.map((f) => (
                    <option key={f.path} value={f.path}>
                      {f.title}
                    </option>
                  ))}
                </select>
                <Button onClick={() => setPickerOpen(true)}>Browse…</Button>
              </div>
              <div className="text-sm text-secondary font-mono break-all">
                {outputFolder}
              </div>
            </div>
          )}

          <Fieldset>
            <FileListInput
              selectedFiles={selectedFiles}
              setSelectedFiles={setSelectedFiles}
              torrentDetails={listTorrentResponse.details}
              torrentStats={null}
            />
          </Fieldset>

          {/* <Fieldset label="Options">
            <FormCheckbox
              label="Increase timeouts"
              checked={unpopularTorrent}
              onChange={() => setUnpopularTorrent(!unpopularTorrent)}
              help="This might be useful for unpopular torrents with few peers. It will slow down fast torrents though."
              name="increase_timeouts"
            />
          </Fieldset> */}
        </Form>
      );
    }
  };
  return (
    <Modal isOpen={true} onClose={clear} title="Add Torrent">
      {pickerOpen && (
        <DirectoryPickerModal
          initialPath={selectedBase || outputFolder}
          onSelect={(path) => {
            selectBase(path);
            setPickerOpen(false);
          }}
          onClose={() => setPickerOpen(false)}
        />
      )}
      <ModalBody>
        {getBody()}
        <ErrorComponent error={uploadError} />
      </ModalBody>
      <ModalFooter>
        {uploading && <Spinner />}
        <Button onClick={clear} variant="cancel">
          Cancel
        </Button>
        <Button
          onClick={handleUpload}
          variant="primary"
          disabled={listTorrentLoading || uploading || selectedFiles.size == 0}
        >
          OK
        </Button>
      </ModalFooter>
    </Modal>
  );
};
