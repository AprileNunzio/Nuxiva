import React from 'react';
import { OSAppLayout, OSSidebar, OSInspector, formatBytes, formatTime, Loading, Empty } from '../shared/kit';
import { UniversalFileViewer } from './FileViewer';
import { FolderPlus, RefreshCw, Eye, ArrowUp, LayoutGrid, List, UploadCloud } from 'lucide-react';
import './style.css';
import { useExplorerView } from './useExplorerView';
import { ExplorerInspector } from './ExplorerInspector';
import { ExplorerSidebarFooter } from './ExplorerSidebarFooter';

export const View: React.FC = () => {
  const s = useExplorerView();
  const { t, lang, assistant, overview, subpath, setSubpath, uncPath, loading, error, selectedItem, setSelectedItem, openFile, setOpenFile, viewMode, setViewMode, creatingFolder, newFolderName, setNewFolderName, folderModalOpen, setFolderModalOpen, isUploading, uploadStatus, uploadProgress, loadOverview, loadFiles, handleUploadFiles, openPicker, fileInput, searchQuery, filteredItems, handleCreateFolder, getFileIcon, sidebarItems, activeSidebarId, navigateUp } = s;
  if (openFile) {
    const fileUnc = uncPath ? `${uncPath}\\${openFile.name}` : openFile.name;
    return (
      <UniversalFileViewer
        file={openFile}
        uncPath={fileUnc}
        onClose={() => setOpenFile(null)}
      />
    );
  }

  return (
    <div className="h-full w-full flex flex-col overflow-hidden bg-slate-50">
      {fileInput}
      <OSAppLayout
        onFilesDrop={handleUploadFiles}
        isUploading={isUploading}
        uploadStatus={uploadStatus}
        uploadProgress={uploadProgress}
        dropLabel={t('drop_files')}
        dropHint={t('drop_files_hint')}
        sidebar={
          <OSSidebar
            title={t('smb_folders')}
            items={sidebarItems}
            activeId={activeSidebarId}
            onSelect={(id) => {
              setSubpath(id);
              setOpenFile(null);
            }}
            footer={overview ? <ExplorerSidebarFooter s={s} /> : null}
          />
        }
        content={
          <div className="flex h-full flex-col overflow-hidden">
            <header className="flex flex-wrap items-center justify-between gap-2 border-b border-slate-200/80 bg-white px-4 py-2">
              <div className="flex items-center gap-2 min-w-0">
                {subpath && (
                  <button
                    type="button"
                    onClick={navigateUp}
                    title={t('up_folder')}
                    className="inline-flex items-center justify-center rounded-lg border border-slate-200 bg-white p-1 text-slate-600 hover:bg-slate-50 hover:text-slate-900 transition"
                  >
                    <ArrowUp className="h-4 w-4" />
                  </button>
                )}
                <div className="min-w-0">
                  <span className="block truncate text-xs font-bold text-slate-800">
                    {subpath ? subpath.split('/').pop() : assistant.name}
                  </span>
                  {uncPath && (
                    <span className="block truncate text-[10px] font-mono text-slate-400" title={uncPath}>
                      {uncPath}
                    </span>
                  )}
                </div>
              </div>

              <div className="flex items-center gap-2">
                <button
                  type="button"
                  onClick={openPicker}
                  className="inline-flex items-center gap-1.5 rounded-lg border border-slate-200 bg-white px-2.5 py-1 text-xs font-medium text-slate-700 hover:bg-slate-50 transition"
                  title={t('upload_file')}
                >
                  <UploadCloud className="h-3.5 w-3.5 text-blue-600" />
                  <span className="hidden sm:inline">{t('upload_file')}</span>
                </button>
                <button
                  type="button"
                  onClick={() => setFolderModalOpen(true)}
                  className="inline-flex items-center gap-1.5 rounded-lg border border-slate-200 bg-white px-2.5 py-1 text-xs font-medium text-slate-700 hover:bg-slate-50 transition"
                >
                  <FolderPlus className="h-3.5 w-3.5 text-blue-600" />
                  <span className="hidden sm:inline">{t('new_folder')}</span>
                </button>
                <button
                  type="button"
                  onClick={() => {
                    void loadOverview();
                    void loadFiles(subpath);
                  }}
                  title={t('refresh')}
                  className="inline-flex items-center justify-center rounded-lg border border-slate-200 bg-white p-1 text-slate-600 hover:bg-slate-50 transition"
                >
                  <RefreshCw className="h-3.5 w-3.5" />
                </button>
                <div className="flex items-center rounded-lg border border-slate-200 bg-slate-100 p-0.5">
                  <button
                    type="button"
                    onClick={() => setViewMode('grid')}
                    aria-pressed={viewMode === 'grid'}
                    title={t('grid_view')}
                    className={`rounded p-1 transition ${
                      viewMode === 'grid' ? 'bg-white text-blue-600 shadow-2xs' : 'text-slate-500 hover:text-slate-900'
                    }`}
                  >
                    <LayoutGrid className="h-3.5 w-3.5" />
                  </button>
                  <button
                    type="button"
                    onClick={() => setViewMode('list')}
                    aria-pressed={viewMode === 'list'}
                    title={t('list_view')}
                    className={`rounded p-1 transition ${
                      viewMode === 'list' ? 'bg-white text-blue-600 shadow-2xs' : 'text-slate-500 hover:text-slate-900'
                    }`}
                  >
                    <List className="h-3.5 w-3.5" />
                  </button>
                </div>
              </div>
            </header>

            {folderModalOpen && (
              <form
                onSubmit={handleCreateFolder}
                className="flex items-center gap-2 border-b border-blue-200 bg-blue-50/70 px-4 py-2.5 animate-fadeIn"
              >
                <FolderPlus className="h-4 w-4 text-blue-600 shrink-0" />
                <span className="text-xs font-semibold text-blue-900">{t('new_folder')}:</span>
                <input
                  type="text"
                  autoFocus
                  placeholder={t('folder_name_placeholder')}
                  value={newFolderName}
                  onChange={(e) => setNewFolderName(e.target.value)}
                  className="flex-1 rounded border border-blue-300 bg-white px-2 py-1 text-xs text-slate-800 placeholder-slate-400 focus:outline-none focus:ring-1 focus:ring-blue-500"
                />
                <button
                  type="submit"
                  disabled={creatingFolder || !newFolderName.trim()}
                  className="rounded bg-blue-600 px-3 py-1 text-xs font-semibold text-white hover:bg-blue-700 disabled:opacity-50"
                >
                  {creatingFolder ? '…' : t('create')}
                </button>
                <button
                  type="button"
                  onClick={() => {
                    setFolderModalOpen(false);
                    setNewFolderName('');
                  }}
                  className="rounded border border-slate-200 bg-white px-2.5 py-1 text-xs font-medium text-slate-600 hover:bg-slate-50"
                >
                  {t('cancel')}
                </button>
              </form>
            )}

            <div className="flex-1 overflow-auto p-4">
              {loading && <Loading label={t('loading_contents')} />}
              {error && (
                <div className="rounded-xl border border-rose-200 bg-rose-50 p-4 text-xs text-rose-700">
                  {error}
                </div>
              )}
              {!loading && !error && filteredItems.length === 0 && (
                <Empty>
                  {searchQuery ? t('empty_search') : t('empty_folder')}
                </Empty>
              )}

              {!loading && !error && filteredItems.length > 0 && viewMode === 'grid' && (
                <div className="grid grid-cols-[repeat(auto-fill,minmax(110px,1fr))] gap-3">
                  {filteredItems.map((item) => {
                    const isSelected = selectedItem?.path === item.path;
                    return (
                      <div
                        key={item.path}
                        onClick={() => setSelectedItem(item)}
                        onDoubleClick={() => {
                          if (item.is_dir) {
                            setSubpath(item.path);
                          } else {
                            setOpenFile(item);
                          }
                        }}
                        className={`group flex flex-col items-center justify-center gap-2 rounded-xl border p-3 text-center cursor-pointer transition select-none ${
                          isSelected
                            ? 'border-blue-500 bg-blue-50/80 shadow-xs ring-1 ring-blue-500'
                            : 'border-slate-200/80 bg-white hover:border-slate-300 hover:bg-slate-50/80'
                        }`}
                      >
                        <div className="rounded-lg p-2 transition group-hover:scale-105">
                          {getFileIcon(item)}
                        </div>
                        <span
                          className="w-full truncate text-xs font-medium text-slate-700"
                          title={item.name}
                        >
                          {item.name}
                        </span>
                        <span className="text-[10px] text-slate-400 font-mono">
                          {item.is_dir ? t('shared_folder') : formatBytes(item.size)}
                        </span>
                      </div>
                    );
                  })}
                </div>
              )}

              {!loading && !error && filteredItems.length > 0 && viewMode === 'list' && (
                <div className="overflow-hidden rounded-xl border border-slate-200 bg-white shadow-2xs">
                  <table className="w-full text-left text-xs">
                    <thead>
                      <tr className="border-b border-slate-200 bg-slate-50/70 text-[11px] font-bold uppercase text-slate-500">
                        <th className="px-3 py-2">{t('title')}</th>
                        <th className="px-3 py-2 w-28">{t('size')}</th>
                        <th className="px-3 py-2 w-40">{t('last_modified')}</th>
                        <th className="px-3 py-2 w-20 text-right">{t('open')}</th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-slate-100">
                      {filteredItems.map((item) => {
                        const isSelected = selectedItem?.path === item.path;
                        return (
                          <tr
                            key={item.path}
                            onClick={() => setSelectedItem(item)}
                            onDoubleClick={() => {
                              if (item.is_dir) {
                                setSubpath(item.path);
                              } else {
                                setOpenFile(item);
                              }
                            }}
                            className={`cursor-pointer transition select-none ${
                              isSelected ? 'bg-blue-50/80 text-blue-900 font-medium' : 'hover:bg-slate-50'
                            }`}
                          >
                            <td className="px-3 py-2">
                              <div className="flex items-center gap-2 truncate">
                                {getFileIcon(item)}
                                <span className="truncate">{item.name}</span>
                              </div>
                            </td>
                            <td className="px-3 py-2 font-mono text-slate-500">
                              {item.is_dir ? '—' : formatBytes(item.size)}
                            </td>
                            <td className="px-3 py-2 text-slate-400">
                              {item.mtime > 0 ? formatTime(item.mtime, lang) : '—'}
                            </td>
                            <td className="px-3 py-2 text-right">
                              {!item.is_dir && (
                                <button
                                  type="button"
                                  onClick={(e) => {
                                    e.stopPropagation();
                                    setOpenFile(item);
                                  }}
                                  title={t('open')}
                                  className="inline-flex rounded p-1 text-slate-400 hover:text-blue-600 transition"
                                >
                                  <Eye className="h-3.5 w-3.5" />
                                </button>
                              )}
                            </td>
                          </tr>
                        );
                      })}
                    </tbody>
                  </table>
                </div>
              )}
            </div>
          </div>
        }
        inspector={
          <OSInspector
            title={t('details_and_preview')}
            subtitle={selectedItem ? selectedItem.name : t('no_selection')}
            onClose={() => setSelectedItem(null)}
          >
            {selectedItem ? <ExplorerInspector s={s} /> : null}
          </OSInspector>
        }
        isInspectorOpen={true}
      />
    </div>
  );
};

