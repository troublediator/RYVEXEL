import type { DetectedFileRecord } from "../types/ipc";

type FileTableProps = {
  files: DetectedFileRecord[];
};

function stamp(value: string | null): string {
  return value ?? "not available";
}

export function FileTable({ files }: FileTableProps) {
  if (files.length === 0) {
    return <p className="muted">No walked files are stored for this session.</p>;
  }

  return (
    <div className="table-wrap">
      <table className="data-table">
        <thead>
          <tr>
            <th>Name</th>
            <th>Path</th>
            <th>Size</th>
            <th>Allocated</th>
            <th>Created</th>
            <th>Modified</th>
            <th>Accessed</th>
            <th>Status</th>
          </tr>
        </thead>
        <tbody>
          {files.map((file) => (
            <tr key={file.id}>
              <td>{file.name}</td>
              <td className="path-cell">{file.path}</td>
              <td>{file.sizeBytes}</td>
              <td>{file.allocatedBytes ?? "not available"}</td>
              <td>{stamp(file.createdAtFs)}</td>
              <td>{stamp(file.modifiedAtFs)}</td>
              <td>{stamp(file.accessedAtFs)}</td>
              <td>{file.skipReason ?? file.analysisStatus}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <p className="muted">
        Accessed time is a filesystem timestamp. It is not the last time an application ran.
      </p>
    </div>
  );
}
