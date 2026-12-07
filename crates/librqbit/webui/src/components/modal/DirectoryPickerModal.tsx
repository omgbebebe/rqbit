import { useContext, useEffect, useState } from "react";
import { BrowseOutputFolderResponse } from "../../api-types";
import { APIContext } from "../../context";
import { ErrorComponent } from "../ErrorComponent";
import { ErrorWithLabel } from "../../rqbit-web";
import { Spinner } from "../Spinner";
import { Modal } from "./Modal";
import { ModalBody } from "./ModalBody";
import { ModalFooter } from "./ModalFooter";
import { Button } from "../buttons/Button";
import { FormInput } from "../forms/FormInput";

export const DirectoryPickerModal = (props: {
  initialPath: string;
  onSelect: (path: string) => void;
  onClose: () => void;
}) => {
  const { initialPath, onSelect, onClose } = props;
  const API = useContext(APIContext);
  const [currentPath, setCurrentPath] = useState(initialPath);
  const [browseResult, setBrowseResult] =
    useState<BrowseOutputFolderResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<ErrorWithLabel | null>(null);
  const [newFolderOpen, setNewFolderOpen] = useState(false);
  const [newFolderName, setNewFolderName] = useState("");
  const [creating, setCreating] = useState(false);
  const [topPath, setTopPath] = useState<string | null>(null);

  useEffect(() => {
    setLoading(true);
    setError(null);
    let cancelled = false;
    API.browseOutputFolder(currentPath).then(
      (res) => {
        if (cancelled) return;
        setBrowseResult(res);
        setCurrentPath(res.path);
        if (res.parent == null) {
          setTopPath(res.path);
        }
        setLoading(false);
      },
      (e) => {
        if (cancelled) return;
        setError({ text: "Error browsing folder", details: e });
        setLoading(false);
      },
    );
    return () => {
      cancelled = true;
    };
  }, [currentPath]);

  const handleCreateFolder = () => {
    const name = newFolderName.trim();
    if (!name || name.includes("/") || name.includes("..")) {
      return;
    }
    setCreating(true);
    API.mkdirOutputFolder(`${currentPath}/${name}`).then(
      (res) => {
        setCreating(false);
        setNewFolderOpen(false);
        setNewFolderName("");
        setCurrentPath(res.path);
      },
      (e) => {
        setCreating(false);
        setError({ text: "Error creating folder", details: e });
      },
    );
  };

  const renderBreadcrumb = () => {
    if (!browseResult) {
      return null;
    }
    const segments = browseResult.path.split("/").filter((s) => s.length > 0);
    return (
      <div className="flex flex-wrap items-center gap-1 mb-2 text-sm">
        {segments.map((segment, idx) => {
          const target = "/" + segments.slice(0, idx + 1).join("/");
          const isLast = idx === segments.length - 1;
          const aboveRoot =
            topPath != null &&
            target !== topPath &&
            !target.startsWith(topPath + "/");
          const disabled = isLast || aboveRoot;
          return (
            <span key={target} className="flex items-center gap-1">
              {idx > 0 && <span className="text-secondary">/</span>}
              <button
                className={
                  isLast
                    ? "font-semibold"
                    : disabled
                      ? "text-secondary cursor-not-allowed"
                      : "text-primary hover:underline cursor-pointer"
                }
                disabled={disabled}
                onClick={() => setCurrentPath(target)}
              >
                {segment}
              </button>
            </span>
          );
        })}
      </div>
    );
  };

  const renderBody = () => {
    if (loading && !browseResult) {
      return <Spinner label="Loading folders" />;
    }
    return (
      <>
        {renderBreadcrumb()}
        <div className="flex flex-col max-h-64 overflow-y-auto border border-divider rounded mb-2">
          {browseResult?.parent != null && (
            <button
              className="text-left px-3 py-1.5 hover:bg-surface cursor-pointer text-secondary"
              onClick={() => setCurrentPath(browseResult.parent!)}
            >
              ..
            </button>
          )}
          {browseResult?.dirs.map((dir) => (
            <button
              key={dir.path}
              className="text-left px-3 py-1.5 hover:bg-surface cursor-pointer truncate"
              onClick={() => setCurrentPath(dir.path)}
            >
              {dir.name}
            </button>
          ))}
          {browseResult?.dirs.length === 0 && (
            <div className="px-3 py-1.5 text-secondary">No subfolders</div>
          )}
        </div>
        {newFolderOpen ? (
          <div className="flex items-end gap-2">
            <div className="grow">
              <FormInput
                label="New folder name"
                name="new_folder_name"
                autoFocus
                value={newFolderName}
                onChange={(e) => setNewFolderName(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") {
                    handleCreateFolder();
                  }
                }}
              />
            </div>
            <div className="mb-2 flex gap-2">
              <Button
                variant="primary"
                disabled={
                  creating ||
                  !newFolderName.trim() ||
                  newFolderName.includes("/") ||
                  newFolderName.includes("..")
                }
                onClick={handleCreateFolder}
              >
                Create
              </Button>
              <Button
                variant="cancel"
                onClick={() => {
                  setNewFolderOpen(false);
                  setNewFolderName("");
                }}
              >
                Cancel
              </Button>
            </div>
          </div>
        ) : (
          <Button onClick={() => setNewFolderOpen(true)}>New folder</Button>
        )}
      </>
    );
  };

  return (
    <Modal isOpen={true} onClose={onClose} title="Select output folder">
      <ModalBody>
        {renderBody()}
        <ErrorComponent error={error} remove={() => setError(null)} />
      </ModalBody>
      <ModalFooter>
        {loading && <Spinner />}
        <Button onClick={onClose} variant="cancel">
          Cancel
        </Button>
        <Button
          variant="primary"
          disabled={loading || browseResult == null}
          onClick={() => browseResult && onSelect(browseResult.path)}
        >
          Select this folder
        </Button>
      </ModalFooter>
    </Modal>
  );
};
