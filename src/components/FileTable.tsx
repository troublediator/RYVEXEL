import { useLocale } from "../i18n/LocaleContext";
import type { DetectedFileRecord } from "../types/ipc";

type FileTableProps = {
  files: DetectedFileRecord[];
};

export function FileTable({ files }: FileTableProps) {
  const { messages } = useLocale();

  if (files.length === 0) {
    return <p className="muted">{messages.fileTable.empty}</p>;
  }

  const stamp = (value: string | null): string => value ?? messages.notAvailable;

  return (
    <div className="table-wrap">
      <table className="data-table">
        <thead>
          <tr>
            <th>{messages.fileTable.name}</th>
            <th>{messages.fileTable.path}</th>
            <th>{messages.fileTable.size}</th>
            <th>{messages.fileTable.allocated}</th>
            <th>{messages.fileTable.created}</th>
            <th>{messages.fileTable.modified}</th>
            <th>{messages.fileTable.accessed}</th>
            <th>{messages.fileTable.status}</th>
          </tr>
        </thead>
        <tbody>
          {files.map((file) => (
            <tr key={file.id}>
              <td>{file.name}</td>
              <td className="path-cell">{file.path}</td>
              <td>{file.sizeBytes}</td>
              <td>{file.allocatedBytes ?? messages.notAvailable}</td>
              <td>{stamp(file.createdAtFs)}</td>
              <td>{stamp(file.modifiedAtFs)}</td>
              <td>{stamp(file.accessedAtFs)}</td>
              <td>{file.skipReason ?? file.analysisStatus}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <p className="muted">{messages.fileTable.accessedNote}</p>
    </div>
  );
}
