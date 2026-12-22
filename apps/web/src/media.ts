export const readText = (file: File, limit: number) => {
  if (file.size > limit) throw Error("Choose a Smaller File");
  return file.text();
};
